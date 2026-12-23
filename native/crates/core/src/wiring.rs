// SPDX-License-Identifier: GPL-3.0-only

//! The wiring: the run-time bindings of a profile and the dispatch of one input event to
//! them. The old code runner (`CallbackObject`, the virtual buttons,
//! the profile setup), the event handler (`EventHandler`: lookup with mode
//! inheritance, pause, the pending table of spec 06 S38), the mode manager
//! (the mode stack) and the action base (`AbstractFunctor`).
//!
//! Actions plug in through [`ActionFactory`]: one builder per action tag. The contract for
//! porting an action is `claude/plans/rust-action-contract.md`.
//!
//! Single-threaded: a [`Wiring`] lives on the input thread (06 S100). What it does with each
//! input is heard by the run observers ([`observe`]) and, while the Path row is selected, kept
//! as a reason record ([`path_record`], 06 S196).

/// How deep containers may nest before the build gives up (a library that loops).
pub const BUILD_DEPTH_LIMIT: usize = 64;

/// Logical Device sends one after another before the next is dropped (`logical_loop.MAX_HOPS`).
pub const MAX_HOPS: usize = 8;

mod actions;
pub mod binding_stats; // 06 S197: the binding counters behind bindings.stats
mod callbacks;
mod context;
mod dispatch;
mod factory;
mod logical;
mod modes;
pub mod observe;
pub mod path_record;
mod runtime;
mod state;
mod virtual_buttons;

pub use actions::{
    action_ids, is_end_value, property_text, work_out_readers, Action, ActionSequence, Activation,
    ActivationMode, Request, Requests, UnknownAction,
};
pub use callbacks::{MonitorAction, MonitorBinding, MonitorTap, NoticeFn};
pub use context::{ActionContext, ActionProperty, ModeChange, ModeWatchKey};
pub use factory::{ActionBuilder, ActionFactory, BuildContext, BuildHook, DeviceNamer, KeyService};
pub use logical::{LogicalControl, LogicalDevice, LogicalValues};
pub use modes::{Mode, ModeSequence, ModeStack, ResolutionMode, SharedModeSequence};
pub use observe::{observers, BindingId, EventSeen, ObserverId, Observers, RunObserver};
pub use path_record::{note_list, note_reason, BindingReason, ClaimStep, PathRecord, Reason};
pub use runtime::Wiring;
pub use state::{neutral, ControlId, DeviceSnapshot, InputState, InputStateTable, NoInputState};
pub use virtual_buttons::{VirtualAxisButton, VirtualButton, VirtualHatButton};

#[cfg(test)]
mod tests;
