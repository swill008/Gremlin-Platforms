// SPDX-License-Identifier: GPL-3.0-only

//! The program's [`FlowInsertWorld`] (contract D-OWNERS 3, 4): what the Binding Flow Editor's insert reads from the
//! program and makes in it, before the profile's lock (R7). The facts come from the Device Library's store, the
//! program's one `PackWorld` and `PackStore` (over `ProgramWorld`); what an insert's **Create** makes goes to the
//! program's one Logical Device rows and OSC rows, in memory only, so the title shows `*` and the next File › Save
//! Profile writes their files (16 S197, S198; 09 S200; D-Q10 a). The Device Pack keeps saving at once (08): it never
//! comes through here.

use std::sync::Arc;

use gremlin_core::action_library::SavedFlow;
use gremlin_core::flow_insert::outside::{MadeOutside, OutsideOwners};
use gremlin_core::flow_insert::plan::FlowPlan;
use gremlin_core::flow_insert::plan_facts::PlanFacts;
use gremlin_core::profile_model::PageRestore;
use gremlin_core::profile_xml::Element;
use gremlin_ui::backends::flow_insert::FlowInsertWorld;

use crate::library_store::LibraryStore;
use crate::program_owners::ProgramOwners;

/// The insert's world over the program's owners.
pub(crate) struct AppInsertWorld {
    /// The Device Library's store: the program's `PackWorld` and `PackStore`.
    store: Arc<LibraryStore>,
    /// The program's Logical Device and OSC owners, where an insert's Create makes things.
    outside: OutsideOwners,
}

impl AppInsertWorld {
    pub(crate) fn new(
        store: Arc<LibraryStore>,
        owners: &ProgramOwners,
        turns: Arc<dyn gremlin_core::burst::Turns>,
    ) -> Self {
        Self {
            store,
            outside: OutsideOwners::new(
                Arc::clone(&owners.logical),
                Arc::clone(&owners.osc),
                turns,
            ),
        }
    }
}

impl FlowInsertWorld for AppInsertWorld {
    fn facts(&self, flow: &SavedFlow) -> PlanFacts {
        PlanFacts::gather(flow, &*self.store, &*self.store)
    }

    fn box_facts(&self, boxes: &[Element]) -> PlanFacts {
        PlanFacts::gather_boxes(boxes, &[], &*self.store, &*self.store)
    }

    fn make_outside(&self, plan: &FlowPlan) -> Result<MadeOutside, String> {
        self.outside.make(plan)
    }

    fn take_back(&self, made: &MadeOutside) {
        self.outside.take_back(made);
    }

    fn restore(&self) -> PageRestore {
        self.outside.page_restore()
    }

    fn take_note(&self) -> Option<String> {
        self.outside.take_note()
    }
}

/// Installs the program's insert world (with the other screens, before any QML loads; `program/screens.rs`).
/// Answers its owners: the shared items' world is installed over the same ones (`shared_world`), so the
/// FlowEditor place has one page restore and a Redo's note is kept where the insert reads it.
pub(crate) fn install(store: &Arc<LibraryStore>, owners: &ProgramOwners) -> OutsideOwners {
    let world = AppInsertWorld::new(
        Arc::clone(store),
        owners,
        Arc::new(crate::program_screens::QtTurns),
    );
    let outside = world.outside.clone();
    gremlin_ui::backends::flow_insert::install(Arc::new(world));
    outside
}

#[cfg(test)]
mod tests;
