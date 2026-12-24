// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library over the running program (feature `qt`; 16 S170, 10 S84): the store
//! ([`ActionLibrary`]) made over the program's folders, version, places and change notice.
//! [`crate::library_wiring::build`] calls [`install_action_library`] and keeps the answer for
//! Move... (the folder follows the Device Library's) and for the windows' installs (B, C).
//!
//! The store has no handle on the open profile, its model, its edit lock, Undo or History, so
//! the Library's own files work while the profile runs (16 S175) and nothing the store does is
//! written to Tools > History (16 S174, S179).

use std::sync::Arc;

use gremlin_core::action_library::starter::STARTER;
use gremlin_core::action_library::{load_built_ins, ActionLibrary};
use gremlin_core::clock::Clock;
use gremlin_core::data_folder::DataFolders;
use gremlin_core::file_refs::Places;
use gremlin_core::notices::{Notice, NoticeHub, Origin, Topic};

/// Builds the store over the program: the folder beside the Device Library's
/// ([`DataFolders::action_library_dir`]), the program's version, the user's [`Places`] (the
/// same ones the Device Library's pack uses), the built-in flows, a `log::warn!` line for each
/// file left out of the list (16 S176: "Action Library: <file> can't be read: <reason>; it is
/// left out of the list.") and [`Topic::ActionLibraryChanged`] after each change of the list.
pub(crate) fn install_action_library(
    folders: &DataFolders,
    version: &str,
    places: Places,
    notices: Arc<dyn NoticeHub>,
    clock: Arc<dyn Clock>,
) -> Arc<ActionLibrary> {
    let note: Arc<dyn Fn(&str) + Send + Sync> =
        Arc::new(|line| log::warn!(target: "system", "{line}"));
    let changed: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        notices.send(Notice::Plain(Topic::ActionLibraryChanged), Origin::Rust);
    });
    Arc::new(ActionLibrary::new(
        folders.action_library_dir(),
        version.to_owned(),
        places,
        load_built_ins(STARTER),
        note,
        changed,
        clock,
    ))
}

#[cfg(test)]
mod tests;
