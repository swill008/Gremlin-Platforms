// SPDX-License-Identifier: GPL-3.0-only

//! What inserting a library flow into the Binding Flow Editor reads from the rest of the
//! program (16 S189-S199; contract D 3.6): the Action Library's store and what this PC has for a
//! flow's boxes ([`PlanFacts`]), asked before the profile's lock (R7). One installed
//! [`FlowInsertWorld`] (`app/flow_editor_host/insert_world.rs` installs it before any QML
//! loads), in the `backends/flow_editor.rs` pattern; the editor's rules take it at their start,
//! and its tests hand them a fake.

use std::sync::{Arc, Mutex};

use gremlin_core::action_library::{ActionLibrary, SavedFlow};
use gremlin_core::flow_insert::outside::MadeOutside;
use gremlin_core::flow_insert::plan::FlowPlan;
use gremlin_core::flow_insert::plan_facts::PlanFacts;
use gremlin_core::profile_model::PageRestore;
use gremlin_core::profile_xml::Element;

/// The program's side of the editor's insert. No call is made while the profile is held.
pub trait FlowInsertWorld: Send + Sync {
    /// Group A's store. The one way to it is the Action Library window's installed env
    /// (`backends::action_library`); a test fake answers its own.
    fn library(&self) -> Option<Arc<ActionLibrary>> {
        super::action_library::env().map(|env| env.store())
    }
    /// What this PC and the program have for a flow's boxes, with its own OSC target rows
    /// (`PlanFacts::gather` over the program's pack world and store).
    fn facts(&self, flow: &SavedFlow) -> PlanFacts;
    /// The same for the chart's boxes (`PlanFacts::gather_boxes(boxes, &[], ..)`), for their red
    /// marks (16 S197; D-Q12 a).
    fn box_facts(&self, boxes: &[Element]) -> PlanFacts;
    /// 16 S197, 09 S200, D-Q10 a: makes in memory what `plan.choices` selects of the plan's missing
    /// Logical Device inputs, OSC inputs and OSC targets (nothing is saved; the title shows `*`).
    /// Called after the final plan and before the profile's lock. Err: nothing was made, the
    /// owner's sentence to show.
    fn make_outside(&self, plan: &FlowPlan) -> Result<MadeOutside, String>;
    /// The insert's step was refused after [`make_outside`](Self::make_outside): takes `made`
    /// out again.
    fn take_back(&self, made: &MadeOutside);
    /// The FlowEditor page restore (D-OWNERS 2): registered on the model before an insert's step
    /// that made something; it takes out (Undo) or puts back (Redo) what the step's page part
    /// names.
    fn restore(&self) -> PageRestore;
    /// What the last put-back changed on its way (a Redo's "Button 3 was taken, so the input came
    /// back as Button 4."), once; None when nothing.
    fn take_note(&self) -> Option<String>;
}

static WORLD: Mutex<Option<Arc<dyn FlowInsertWorld>>> = Mutex::new(None);

/// Installs the program's side (the app, at start-up; replaces an earlier one).
pub fn install(world: Arc<dyn FlowInsertWorld>) {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = Some(world);
}

/// Takes the program's side away (program end, tests).
pub fn uninstall() {
    *WORLD.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The installed world. The lock is let go before the caller uses it.
pub fn installed() -> Option<Arc<dyn FlowInsertWorld>> {
    WORLD.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
