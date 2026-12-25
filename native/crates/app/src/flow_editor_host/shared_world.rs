// SPDX-License-Identifier: GPL-3.0-only

//! The Binding Flow Editor's [`SharedItemsWorld`] over the program's owners (16 S325; 09 S200;
//! contract edit-on-the-chart 3.8, 6.1): a Send OSC target's host and port, or a Logical Device
//! input's name, edited from a box goes to the program's one OSC rows and Logical Device rows
//! (`ProgramOwners.osc` / `.logical`) through the same `OutsideOwners` the editor's insert world
//! makes through (`insert_world.rs`). So the FlowEditor place has one page restore whichever
//! step registered last, and a Redo's note is kept where the insert world reads it.

use std::sync::Arc;

use gremlin_core::flow_insert::outside::OutsideOwners;
use gremlin_core::flow_insert::shared_edit::{SharedChange, SharedEdit};
use gremlin_core::profile_model::PageRestore;
use gremlin_ui::backends::flow_shared::{self, SharedItemsWorld};

use crate::program_owners::ProgramOwners;

/// The program's shared items, edited in memory.
pub(crate) struct AppSharedWorld {
    /// The insert world's owners: a clone holds the same rows, turns and Redo note.
    outside: OutsideOwners,
}

impl AppSharedWorld {
    /// Over the insert world's owners. None when they aren't the program's one rows: the
    /// title's `*`, the pages and File › Save Profile read those, so an edit elsewhere would be
    /// lost.
    pub(crate) fn new(owners: &ProgramOwners, outside: &OutsideOwners) -> Option<Self> {
        let programs = Arc::ptr_eq(&outside.logical, &owners.logical)
            && Arc::ptr_eq(&outside.osc, &owners.osc);
        programs.then(|| Self {
            outside: outside.clone(),
        })
    }
}

impl SharedItemsWorld for AppSharedWorld {
    fn edit_shared(&self, edit: &SharedEdit) -> Result<SharedChange, String> {
        self.outside.edit_shared(edit)
    }

    fn restore(&self) -> PageRestore {
        self.outside.page_restore()
    }
}

/// Installs the world (`shell/program/screens.rs`, after the insert world, over the owners it
/// made); owners that aren't the program's are logged and nothing is installed.
pub(crate) fn install(owners: &ProgramOwners, outside: &OutsideOwners) {
    match AppSharedWorld::new(owners, outside) {
        Some(world) => flow_shared::install(Arc::new(world)),
        None => ::log::error!(
            target: "system",
            "The Binding Flow Editor's shared items weren't set up: not the program's owners"
        ),
    }
}

#[cfg(test)]
mod tests;
