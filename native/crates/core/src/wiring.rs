// SPDX-License-Identifier: GPL-3.0-only

//! The wiring: the run-time bindings of a profile and the dispatch of one input event to
//! them. Python `gremlin/code_runner.py` (`CallbackObject`, the virtual buttons,
//! `_setup_profile`), `gremlin/event_handler.py` (`EventHandler`: lookup with mode
//! inheritance, pause, the pending table of spec 06 S38), `gremlin/mode_manager.py`
//! (the mode stack) and `gremlin/base_classes.py` (`AbstractFunctor`).
//!
//! Actions plug in through [`ActionFactory`]: one builder per action tag. The contract for
//! porting an action is `claude/plans/rust-action-contract.md`.
//!
//! Single-threaded: a [`Wiring`] lives on the input thread (06 S100).

/// How deep containers may nest before the build gives up (a library that loops).
pub const BUILD_DEPTH_LIMIT: usize = 64;

/// Logical Device sends one after another before the next is dropped (`logical_loop.MAX_HOPS`).
pub const MAX_HOPS: usize = 8;

mod actions;
mod callbacks;
mod context;
mod dispatch;
mod factory;
mod logical;
mod modes;
mod runtime;
mod state;
mod virtual_buttons;

pub use actions::{
    action_ids, is_end_value, property_text, work_out_readers, Action, ActionSequence, Activation,
    ActivationMode, Request, Requests, UnknownAction,
};
pub use callbacks::{MonitorAction, MonitorBinding, MonitorTap, NoticeFn};
pub use context::{ActionContext, ActionProperty, ModeChange, ModeWatchKey};
pub use factory::{ActionBuilder, ActionFactory, BuildContext, BuildHook, KeyService};
pub use logical::{LogicalControl, LogicalDevice, LogicalValues};
pub use modes::{Mode, ModeSequence, ModeStack, ResolutionMode, SharedModeSequence};
pub use runtime::Wiring;
pub use state::{neutral, ControlId, DeviceSnapshot, InputState, InputStateTable, NoInputState};
pub use virtual_buttons::{VirtualAxisButton, VirtualButton, VirtualHatButton};

#[cfg(test)]
mod tests;
