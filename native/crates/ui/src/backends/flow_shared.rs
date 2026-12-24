// SPDX-License-Identifier: GPL-3.0-only

//! What an in-place edit of a shared item on a Binding Flow Editor box changes in the rest of
//! the program (16 S325; 09 S200; contract edit-on-the-chart 3.7, 3.8): a Send OSC target's
//! host and port, or a Logical Device input's name, changed in memory in its own owner (the
//! title shows `*`; the next File › Save Profile writes it), and the FlowEditor page restore its
//! Undo step registers. One installed [`SharedItemsWorld`] (`app/flow_editor_host/shared_world.rs`
//! installs it before any QML loads), in the `backends/flow_editor.rs` pattern; the editor's
//! rules take it at their start, and their tests hand them a fake.
//!
//! No call is made while the profile is held (R7).

use std::sync::{Arc, Mutex};

use gremlin_core::flow_insert::shared_edit::{SharedChange, SharedEdit};
use gremlin_core::profile_model::PageRestore;

/// The program's side of a shared item edited from a box. No call is made while the profile is
/// held.
pub trait SharedItemsWorld: Send + Sync {
    /// 16 S325, 09 S200: the item changed in memory over the program's one Logical Device rows
    /// and OSC rows (`OutsideOwners::edit_shared`); nothing is saved. `before` and `after` name
    /// only the item edited, so the step's page part touches nothing else. A Logical Device
    /// input's name only, never its kind (question 2 a). Err: nothing changed, the owner's
    /// sentence to show.
    fn edit_shared(&self, edit: &SharedEdit) -> Result<SharedChange, String>;
    /// The FlowEditor page restore: the same `OutsideOwners::page_restore()` the insert's world
    /// gives, so an insert's step and an edit's step are put back by one function whichever
    /// registered last (one restore per place, the newest stands).
    fn restore(&self) -> PageRestore;
}

static WORLD: Mutex<Option<Arc<dyn SharedItemsWorld>>> = Mutex::new(None);

/// Installs the program's side (the app, at start-up; replaces an earlier one).
pub fn install(world: Arc<dyn SharedItemsWorld>) {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(world);
}

/// Takes the program's side away (program end, tests).
pub fn uninstall() {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The installed world. The lock is let go before the caller uses it.
pub fn installed() -> Option<Arc<dyn SharedItemsWorld>> {
    WORLD.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
