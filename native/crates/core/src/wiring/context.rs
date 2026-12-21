// SPDX-License-Identifier: GPL-3.0-only

//! The context an action runs with, and the mode-change watchers.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::actions::Request;
use super::runtime::{Dispatch, Table};
use super::state::InputState;
use crate::clock::Clock;
use crate::event::{Event, InputKey, InputType};
use crate::output::Outputs;
use crate::run_scope::{ActionTimer, AtStop, RunScope};

// ---- The context an action runs with ----------------------------------------------------

/// What an action writes through while it runs: outputs, Run timers, requests and Logical
/// Device sends. Made by the wiring for each binding (and each due timer) on the input thread.
pub struct ActionContext<'a> {
    pub outputs: &'a mut Outputs,
    pub(super) dispatch: &'a mut Dispatch,
    /// False for the timers fired at Stop: input is cut, their sends are dropped.
    pub(super) live: bool,
    /// What the parents pass down (Python's `properties` argument).
    pub(super) properties: Vec<ActionProperty>,
}

impl<'a> ActionContext<'a> {
    pub(super) fn new(outputs: &'a mut Outputs, dispatch: &'a mut Dispatch, live: bool) -> Self {
        Self {
            outputs,
            dispatch,
            live,
            properties: Vec::new(),
        }
    }

    /// The Run's clock (the input thread's; a `VirtualClock` in tests).
    pub fn clock(&self) -> Arc<dyn Clock> {
        self.dispatch.run_scope.clock()
    }

    /// Python `clock.monotonic()` on the Run's clock.
    pub fn monotonic(&self) -> Duration {
        self.clock().monotonic()
    }

    /// Python `clock.now()` on the Run's clock.
    pub fn now(&self) -> SystemTime {
        self.clock().now()
    }

    /// The properties the parents passed down; a binding starts with none, so does a timer
    /// (Python passes `[]` there).
    pub fn properties(&self) -> &[ActionProperty] {
        &self.properties
    }

    pub fn has_property(&self, property: ActionProperty) -> bool {
        self.properties.contains(&property)
    }

    /// Runs `f` (the children) with `property` added to what is passed down
    /// (`properties + [property]`, e.g. Smart Toggle's DisableAutoRelease).
    pub fn with_property<R>(
        &mut self,
        property: ActionProperty,
        f: impl FnOnce(&mut ActionContext<'_>) -> R,
    ) -> R {
        let len = self.properties.len();
        self.properties.push(property);
        let result = f(self);
        self.properties.truncate(len);
        result
    }

    /// Calls `f` at every mode change of this Run until it returns true (Python
    /// `ModeChangeActions.register`; 06 S88). A key already watched gets the new `f` in its
    /// place. Run start and Stop forget every watch; Stop's own mode change calls none.
    pub fn watch_mode_change<F>(&mut self, key: ModeWatchKey, f: F)
    where
        F: FnMut(&ModeChange<'_>) -> bool + Send + 'static,
    {
        let watchers = &mut self.dispatch.mode_watchers;
        match watchers.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = Box::new(f),
            None => watchers.push((key, Box::new(f))),
        }
    }

    /// `ModeChangeActions.unregister`.
    pub fn unwatch_mode_change(&mut self, key: &ModeWatchKey) {
        self.dispatch.mode_watchers.retain(|(k, _)| k != key);
    }

    /// Calls `f` on the input thread after `delay` (Python `run_scope.timer`); Stop cancels
    /// it, or runs it at once with [`AtStop::Fire`].
    pub fn timer<F>(&self, name: &str, delay: Duration, at_stop: AtStop, f: F) -> ActionTimer
    where
        F: FnOnce(&mut ActionContext<'_>) + Send + 'static,
    {
        // The chain of the event that set the timer goes on when it fires (`logical_loop`, 06
        // S94a: a macro step or a delayed send continues its event's chain).
        let path = self.dispatch.ld_path.clone();
        // A one-end parent (a press-only Condition) stays one-end when its timer fires: no
        // release would end a hold the timer's press started. Nothing else is carried.
        let one_end = self.has_property(ActionProperty::OneEnd);
        self.dispatch
            .run_scope
            .timer(name, delay, at_stop, move |ctx| {
                ctx.dispatch.ld_path = path;
                if one_end {
                    ctx.properties.push(ActionProperty::OneEnd);
                }
                f(ctx);
            })
    }

    /// Like [`timer`](Self::timer), but `f` runs with the properties the parents pass down
    /// now: Python's closure keeps `properties` (`_pulse_event`'s release). Other timers
    /// start with none.
    pub fn timer_keeping_properties<F>(
        &self,
        name: &str,
        delay: Duration,
        at_stop: AtStop,
        f: F,
    ) -> ActionTimer
    where
        F: FnOnce(&mut ActionContext<'_>) + Send + 'static,
    {
        let properties = self.properties.clone();
        self.timer(name, delay, at_stop, move |ctx| {
            ctx.properties = properties;
            f(ctx);
        })
    }

    pub fn run_scope(&self) -> &RunScope {
        &self.dispatch.run_scope
    }

    /// Other inputs' and outputs' state now (Condition's checks); a Logical Device control
    /// reads from the Run's Logical Device.
    pub fn inputs(&self) -> &dyn InputState {
        &self.dispatch.inputs
    }

    /// A mode or pause request, applied once the binding returns, or before its next
    /// Logical Device send.
    pub fn request(&self, request: Request) {
        self.dispatch.requests.push(request);
    }

    /// Sends `event` (a Logical Device input) into dispatch at once: its bindings run before
    /// this returns, as Python's emit on the input thread does (`modules/runtime.py`, 06
    /// S100); requests made so far are applied first. Leave `event.mode` empty for the
    /// current mode.
    ///
    /// Returns false when the send was dropped: the loop guard stopped it (a loop between
    /// controls, told once), or input is cut (Stop). A relative loop ends then (06 S94).
    pub fn send_logical(&mut self, mut event: Event) -> bool {
        if !self.live {
            return false;
        }
        event.synthetic = true;
        self.dispatch.send_logical(self.outputs, event)
    }

    /// The Logical Device controls the event under way came through (`logical_loop.chain_of`);
    /// an action that sends later, from its own timer, keeps this to continue the chain.
    pub fn logical_chain(&self) -> Vec<(InputType, u32)> {
        self.dispatch.ld_path.clone()
    }

    /// [`send_logical`](Self::send_logical) continuing `chain`, or this thread's chain when
    /// that is longer (`logical_loop.guarded(..., chain)`).
    pub fn send_logical_in_chain(&mut self, chain: &[(InputType, u32)], event: Event) -> bool {
        let current = &mut self.dispatch.ld_path;
        if chain.len() <= current.len() {
            return self.send_logical(event);
        }
        let before = std::mem::replace(current, chain.to_vec());
        let sent = self.send_logical(event);
        self.dispatch.ld_path = before;
        sent
    }
}

/// What an action passes down to its children (Python `ActionProperty`, gremlin/types.py:542).
/// Only the ones read at Run time are here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionProperty {
    /// The outputs below do not hold the binding pending for their release (Smart Toggle;
    /// Map to vJoy and Map to Logical Device read it).
    DisableAutoRelease,
    /// The parent acts on the press only, or on the release only: Map to vJoy sets its
    /// button without holding it, as no release would end the hold.
    OneEnd,
}

/// What a mode-change watch is kept under (Python's `Hashable` key): an owner (the action's
/// id) and an input.
pub type ModeWatchKey = (String, InputKey);

pub(super) type ModeWatcher = Box<dyn FnMut(&ModeChange<'_>) -> bool + Send>;

/// A mode change as a watch sees it (`ModeChangeCallback(old_mode, new_mode)`).
pub struct ModeChange<'a> {
    pub old_mode: &'a str,
    pub new_mode: &'a str,
    pub(super) lookup: &'a Table,
}

impl ModeChange<'_> {
    /// Whether both modes route `key` to the same binding (06 S88, `is_same_binding`).
    pub fn is_same_binding(&self, key: &InputKey, old_mode: &str, new_mode: &str) -> bool {
        same_binding(self.lookup, key, old_mode, new_mode)
    }
}

/// `EventHandler.is_same_binding` (gremlin/event_handler.py:689): an inheriting mode shares
/// its parent's list; no binding in either mode is not the same binding.
pub(super) fn same_binding(lookup: &Table, key: &InputKey, old_mode: &str, new_mode: &str) -> bool {
    let list = |mode: &str| lookup.get(mode).and_then(|t| t.get(key)).copied();
    matches!((list(old_mode), list(new_mode)), (Some(a), Some(b)) if a == b)
}
