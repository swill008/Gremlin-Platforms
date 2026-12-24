// SPDX-License-Identifier: GPL-3.0-only

//! The context an action runs with, and the mode-change watchers.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::actions::Request;
use super::graph::Walk;
use super::runtime::{Dispatch, Table};
use super::state::InputState;
use crate::clock::Clock;
use crate::event::{Event, InputKey, InputType, Value};
use crate::flow::ConnectionId;
use crate::output::Outputs;
use crate::run_scope::{ActionTimer, AtStop, RunScope};

// ---- The context an action runs with ----------------------------------------------------

/// A box of the Run, by its place in the wiring's box table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BoxIndex(pub u32);

impl BoxIndex {
    /// No box: the context of a timer, or of a binding start before its first box.
    pub const NONE: BoxIndex = BoxIndex(u32::MAX);
}

/// How what a box is running for reached it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arrival {
    /// The connection it came in on, a start's own from a start (06 S196); None where no
    /// connection brought it (a timer's context, the unplug's work-out, 05 S105).
    pub connection: Option<ConnectionId>,
    /// That connection leaves a Wait box and its target can reach that Wait box again: the
    /// loop's return (16 S108).
    pub around_loop: bool,
    /// The round of a Wait loop it belongs to; None outside a round (16 S108, 06 S196).
    pub round: Option<WaitRound>,
}

/// A round of a Wait loop: the Wait box whose timer numbered it, and its number from 1
/// (16 S108). Another Wait box it reaches counts it as a fresh arrival: the round is not its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaitRound {
    pub of: BoxIndex,
    pub n: u32,
}

/// What an action writes through while it runs: outputs, Run timers, requests and Logical
/// Device sends. Made by the wiring for each box that runs (and each due timer) on the input
/// thread.
pub struct ActionContext<'a> {
    pub outputs: &'a mut Outputs,
    pub(super) dispatch: &'a mut Dispatch,
    /// False for the timers fired at Stop and the boxes their emits reach: input is cut, so
    /// their requests and Logical Device sends are dropped; their outputs are still written (a
    /// pulse's release lets go, 06: "fire, or flush_pulses at Stop").
    pub(super) live: bool,
    /// What the boxes before this one set around their emit (16 S10: it travels with it). In a
    /// Run timer: what the timer kept ([`timer_keeping_properties`](Self::timer_keeping_properties);
    /// a plain timer only OneEnd), with what its own code adds around an emit.
    pub(super) properties: Vec<ActionProperty>,
    /// The box running now ([`BoxIndex::NONE`] outside one).
    pub(super) current: BoxIndex,
    pub(super) arrival: Arrival,
    /// The binding this run belongs to, and what the pause lets through.
    pub(super) walk: Walk,
}

impl<'a> ActionContext<'a> {
    pub(super) fn new(outputs: &'a mut Outputs, dispatch: &'a mut Dispatch, live: bool) -> Self {
        Self {
            outputs,
            dispatch,
            live,
            properties: Vec::new(),
            current: BoxIndex::NONE,
            arrival: Arrival::default(),
            walk: Walk::default(),
        }
    }

    /// Runs the connections leaving `point` of the box running now, lowest number first, each
    /// to its end before the next (16 S19); each gets its own copy of `value` (16 S17); a box
    /// that fails stops only its own connection (16 S22). True when any box acted.
    pub fn emit(&mut self, point: &str, event: &Event, value: &Value) -> bool {
        let from = self.current;
        self.emit_from_box(from, point, event, value)
    }

    /// [`emit`](Self::emit) from a Run timer the box set: `from` is what
    /// [`current_box`](Self::current_box) gave when the timer was set. What it sends carries
    /// the timer's properties: those passed down when it was set for a
    /// [`timer_keeping_properties`](Self::timer_keeping_properties) (contract 3.6: an Axis
    /// Delta's release keeps a Smart Toggle's DisableAutoRelease), none but OneEnd for a plain
    /// timer (Double Tap's timeout), with what the timer's own code adds around it. The sending box's send (a Wait,
    /// Tempo, Double Tap or Axis Delta timer) is a record of its own, a round of its loop when it has one (16 S108). From a timer
    /// fired at Stop it still reaches the outputs (Tempo's, Double Tap's and Axis Delta's pulse
    /// release); what the boxes it reaches request or send to the Logical Device is dropped.
    pub fn emit_from(&mut self, from: BoxIndex, point: &str, event: &Event, value: &Value) -> bool {
        self.dispatch.emit_round(
            self.outputs,
            from,
            point,
            event,
            value,
            &self.properties,
            &self.walk,
            self.live,
        )
    }

    /// A box's emit: its arrival's Wait round goes on with it (16 S108).
    fn emit_from_box(&mut self, from: BoxIndex, point: &str, event: &Event, value: &Value) -> bool {
        let round = self.arrival.round;
        self.dispatch.emit_point(
            self.outputs,
            from,
            point,
            event,
            value,
            &self.properties,
            &self.walk,
            round,
            self.live,
        )
    }

    /// Resets ([`Action::reset`](super::Action::reset)) each box the connections leaving `point`
    /// of the box running now reach, and the boxes after them, each once: what they left running
    /// stops (05 S145, a Condition on an axis whose point changed). A box left out or of an
    /// unknown kind is skipped, with what lies only past it, and so is a box that leads back to
    /// the box running now: a loop it sits in (a Wait loop through the Condition) goes on.
    pub fn reset_point(&mut self, point: &str) {
        let from = self.current;
        self.dispatch.reset_from(from, point);
    }

    /// The box running now; [`BoxIndex::NONE`] in a timer or outside a box.
    pub fn current_box(&self) -> BoxIndex {
        self.current
    }

    /// How what the box runs for reached it.
    pub fn arrival(&self) -> &Arrival {
        &self.arrival
    }

    /// Who holds an output through the box running now (06 S191, S193): `own`, the number the
    /// box's run object holds by, with the binding start the event came through, so each input
    /// into one shared box (16 S309) holds as a source of its own and the output lets go with
    /// the last of them. A release comes through its press's start, after a mode change too
    /// (06 S38), and a Run timer goes on with the start of the event that set it. Under a box
    /// that holds (a Smart Toggle's DisableAutoRelease) the holder box is the source instead of
    /// the start, so two controls into one Smart Toggle are one holder (D-06-HOLDER).
    pub fn hold_source(&self, own: u32) -> u64 {
        // Under a box that holds (a Smart Toggle) the holder is the source, whichever control
        // fed it (06 S191, D-06-HOLDER); the top bit tells it from a start's number.
        if let Some(holder) = self.walk.holder {
            return (u64::from(own) << 32) | 0x8000_0000 | u64::from(holder.0);
        }
        // 0: a run no binding started.
        let start = self
            .walk
            .start
            .map_or(0, |start| u32::try_from(start + 1).unwrap_or(u32::MAX));
        (u64::from(own) << 32) | u64::from(start)
    }

    /// The device of the binding this run belongs to (its id, as the record names it): the one
    /// whose start the event came through, for a release and a Run timer too; None for a run no
    /// binding started. A box reached by bindings of two devices is one run object (06 S198), so
    /// what it says about a device asks this (16 S109: a Condition's words leave it out).
    pub fn binding_device(&self) -> Option<&str> {
        let start = self.walk.start?;
        self.dispatch
            .binding_ids
            .get(start)
            .map(|binding| binding.device.as_str())
    }

    /// The mode the program is in now (16 S42), not the mode of the binding's lane.
    pub fn current_mode(&self) -> &str {
        self.dispatch.modes.current()
    }

    /// A Hold loop (a Wait box): the release of the control that started it still arrives at
    /// this box while the profile is paused (16 S39, 06 S36). Kept until that release comes.
    pub fn keep_release_while_paused(&mut self) {
        let current = self.current;
        let walk = self.walk.clone();
        self.dispatch.keep_release_while_paused(&walk, current);
    }

    /// The Run's clock (the input thread's; a `VirtualClock` in tests).
    pub fn clock(&self) -> Arc<dyn Clock> {
        self.dispatch.run_scope.clock()
    }

    /// The monotonic time on the Run's clock.
    pub fn monotonic(&self) -> Duration {
        self.clock().monotonic()
    }

    /// The wall-clock time on the Run's clock.
    pub fn now(&self) -> SystemTime {
        self.clock().now()
    }

    /// The properties the boxes before this one set around their emit; a binding starts with
    /// none, and a timer's own code sees only OneEnd (but
    /// [`timer_keeping_properties`](Self::timer_keeping_properties)); its
    /// [`emit_from`](Self::emit_from) sends on all of them.
    pub fn properties(&self) -> &[ActionProperty] {
        &self.properties
    }

    pub fn has_property(&self, property: ActionProperty) -> bool {
        self.properties.contains(&property)
    }

    /// Runs `f` (an emit) with `property` added to what travels with it to every box it
    /// reaches (`properties + [property]`, e.g. Smart Toggle's DisableAutoRelease). In a Run
    /// timer it is added to what the timer's [`emit_from`](Self::emit_from) sends on, and to
    /// what a [`timer_keeping_properties`](Self::timer_keeping_properties) set inside `f` keeps,
    /// as well.
    pub fn with_property<R>(
        &mut self,
        property: ActionProperty,
        f: impl FnOnce(&mut ActionContext<'_>) -> R,
    ) -> R {
        let len = self.properties.len();
        self.properties.push(property);
        // A box that sends on under DisableAutoRelease holds what its outputs write (06 S191).
        let holder = self.walk.holder;
        if property == ActionProperty::DisableAutoRelease && self.current != BoxIndex::NONE {
            self.walk.holder = Some(self.current);
        }
        let result = f(self);
        self.walk.holder = holder;
        self.properties.truncate(len);
        result
    }

    /// Calls `f` at every mode change of this Run until it returns true (06 S88). A key already
    /// watched gets the new `f` in its place. Run start and Stop forget every watch; Stop's own
    /// mode change calls none.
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

    /// Calls `f` on the input thread after `delay`; Stop cancels
    /// it, or runs it at once with [`AtStop::Fire`].
    pub fn timer<F>(&self, name: &str, delay: Duration, at_stop: AtStop, f: F) -> ActionTimer
    where
        F: FnOnce(&mut ActionContext<'_>) + Send + 'static,
    {
        // The chain of the event that set the timer goes on when it fires (`logical_loop`, 06
        // S94a: a macro step or a delayed send continues its event's chain).
        let path = self.dispatch.ld_path.clone();
        // A one-end box before this one (a press-only Condition) stays one-end when its timer
        // fires: no release would end a hold the timer's press started. No other property
        // passed down now is kept (Double Tap's timeout sends with none; contract 3.6 keeps them
        // only through timer_keeping_properties), and the binding the timer belongs to goes on
        // (its rounds' record, 16 S108).
        let one_end = self.properties.contains(&ActionProperty::OneEnd);
        let walk = self.walk.timer_walk();
        self.dispatch
            .run_scope
            .timer(name, delay, at_stop, move |ctx| {
                ctx.dispatch.ld_path = path;
                ctx.walk = walk;
                if one_end {
                    ctx.properties.push(ActionProperty::OneEnd);
                }
                f(ctx);
            })
    }

    /// Like [`timer`](Self::timer), but the properties the parents pass down now are kept: `f`'s
    /// own code sees them ([`properties`](Self::properties), [`has_property`](Self::has_property))
    /// and its [`emit_from`](Self::emit_from) sends them on (contract 3.6: a pulse's release keeps
    /// its press's). A plain timer keeps only OneEnd.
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
    /// this returns, as an emit on the input thread does (06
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

/// What a box sets around its emit, for every box that emit reaches.
/// Only the ones read at Run time are here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionProperty {
    /// The outputs after it do not hold the binding pending for their release (Smart Toggle;
    /// Map to vJoy and Map to Logical Device read it).
    DisableAutoRelease,
    /// A box before it acts on the press only, or on the release only: Map to vJoy sets its
    /// button without holding it, as no release would end the hold.
    OneEnd,
}

/// What a mode-change watch is kept under: an owner (the action's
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

/// Whether two modes share a binding: an inheriting mode shares
/// its parent's list; no binding in either mode is not the same binding.
pub(super) fn same_binding(lookup: &Table, key: &InputKey, old_mode: &str, new_mode: &str) -> bool {
    let list = |mode: &str| lookup.get(mode).and_then(|t| t.get(key)).copied();
    matches!((list(old_mode), list(new_mode)), (Some(a), Some(b)) if a == b)
}
