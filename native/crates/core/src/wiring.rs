// SPDX-License-Identifier: GPL-3.0-only

//! The wiring: the run-time bindings of a profile and the dispatch of one input event to
//! them. The old code runner (`CallbackObject`, the virtual buttons,
//! the profile setup), the event handler (`EventHandler`: lookup with mode
//! inheritance, pause, the pending table of spec 06 S38), the mode manager
//! (the mode stack) and the action base (`AbstractFunctor`).
//!
//! Actions plug in through [`ActionFactory`]: one builder per action tag, one run object per
//! box (16 S10, 06 S198). A binding start runs its connections in order and each box passes
//! what it does on along the connections of a point ([`ActionContext::emit`], [`graph`]).
//!
//! Single-threaded: a [`Wiring`] lives on the input thread (06 S100). What it does with each
//! input is heard by the run observers ([`observe`]) and, while the Path row is selected, kept
//! as a reason record ([`path_record`], 06 S196).

/// Logical Device sends one after another before the next is dropped (`logical_loop.MAX_HOPS`).
pub const MAX_HOPS: usize = 8;

mod actions;
pub mod binding_stats; // 06 S197: the binding counters behind bindings.stats
mod callbacks;
mod context;
mod dispatch;
mod factory;
mod graph; // the Run's boxes and connections (16 S1, S10, S19, S26, S40)
mod logical;
mod modes;
pub mod observe;
pub mod path_record;
mod runtime;
mod state;
mod virtual_buttons;

pub use actions::{
    is_end_value, property_text, Action, Activation, ActivationMode, Explain, Request, Requests,
    UnknownAction,
};
pub use callbacks::{MonitorAction, MonitorBinding, MonitorTap, NoticeFn};
pub use context::{
    ActionContext, ActionProperty, Arrival, BoxIndex, ModeChange, ModeWatchKey, WaitRound,
};
pub use factory::{ActionBuilder, ActionFactory, BuildContext, BuildHook, DeviceNamer, KeyService};
pub use graph::{LeftOut, LeftOutWhy};
// The one input-type rule of the Run, and its one way of naming an input, for the load's warning
// (16 S6; 05 S164).
pub(crate) use dispatch::describe_input;
pub(crate) use graph::build::{box_types, start_behavior};
pub use logical::{LogicalControl, LogicalDevice, LogicalValues};
pub use modes::{Mode, ModeSequence, ModeStack, ResolutionMode, SharedModeSequence};
pub use observe::{observers, BindingId, EventSeen, ObserverId, Observers, RunObserver};
pub use path_record::{
    note_reason, note_step_begin, note_step_end, note_taken, BindingReason, ClaimStep, PathRecord,
    PathStep, Reason, TakenConnection,
};
pub use runtime::{ObserverSet, Wiring};
pub use state::{neutral, ControlId, DeviceSnapshot, InputState, InputStateTable, NoInputState};
pub use virtual_buttons::{VirtualAxisButton, VirtualButton, VirtualHatButton};

#[cfg(test)]
mod tests;
