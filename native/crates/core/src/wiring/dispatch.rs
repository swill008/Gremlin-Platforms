// SPDX-License-Identifier: GPL-3.0-only

//! Dispatch of one input event through the wiring's bindings: the pending table of a release
//! after a mode change (06 S38), the pause, the Trace tab's lines and the reason record, with
//! each path observer's own axis rate window (06 S203).

use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::time::Duration;

use super::actions::Request;
use super::callbacks::{plain_texts, CallbackKind, MonitorBinding, StartRun};
use super::context::{ActionContext, ModeChange};
use super::modes::Mode;
use super::observe::RunObserver;
use super::path_record::{self, PathBuilder, PathRecord, Reason};
use super::runtime::Dispatch;
use super::state::{ControlId, InputState};
use super::MAX_HOPS;
use crate::event::{
    normalize_guid, Event, HatDirection, InputId, InputType, InputValue, ModeType, Value,
};
use crate::log::panic_text;
use crate::mode_notice::{self, ModeCause};
use crate::output::Outputs;
use crate::profile_xml::Profile;
use crate::run_scope::{ActionTimer, ActionTimerFn, AtStop};
use crate::sync::lock;
use crate::trace;

/// The text of a Logical Device loop: the loop's controls, from the dropped
/// control's earlier hop on, named by `label`.
pub(super) fn loop_text(
    path: &[(InputType, u32)],
    key: (InputType, u32),
    label: impl Fn((InputType, u32)) -> String,
) -> String {
    let start = path.iter().rposition(|hop| *hop == key).unwrap_or(0);
    let mut names: Vec<String> = path[start..].iter().map(|hop| label(*hop)).collect();
    names.push(label(key));
    names.join(" → ")
}

impl Dispatch {
    /// Runs one timer function; a panic is logged.
    pub(super) fn run_timer(&mut self, outputs: &mut Outputs, f: ActionTimerFn, live: bool) {
        let path = self.ld_path.clone();
        let outcome = {
            let mut ctx = ActionContext::new(outputs, self, live);
            panic::catch_unwind(AssertUnwindSafe(|| f(&mut ctx)))
        };
        self.ld_path = path;
        if let Err(payload) = outcome {
            let text = panic_text(&*payload);
            log::error!(target: "system", "A timer failed: {text}");
        }
    }

    /// One Logical Device send, dispatched at once; once the chain holds [`MAX_HOPS`] sends the
    /// next is dropped, the loop told once per control and Run (`logical_loop.guarded`, 06
    /// S94).
    pub(super) fn send_logical(&mut self, outputs: &mut Outputs, event: Event) -> bool {
        let key = match event.identifier {
            InputId::Index(id) => (event.event_type, id),
            InputId::Key { .. } => (event.event_type, 0),
        };
        if self.ld_path.len() >= MAX_HOPS {
            let text = format!(
                "Logical Device: a loop between controls was stopped ({})",
                loop_text(&self.ld_path, key, |(t, id)| self
                    .logical
                    .choice_label(t, id))
            );
            if self.ld_loop_told.insert(key) {
                log::warn!(target: "user", "{text} (shown once; it may keep happening)");
            }
            if !self.ld_notified {
                self.ld_notified = true;
                if let Some(notice) = &self.notice {
                    notice("Logical Device Loop", &text);
                }
            }
            self.observers
                .get()
                .each(|o| o.dropped(&event.device_guid, "a Logical Device loop was stopped"));
            return false;
        }
        // Change Mode and Pause act at once, so they hold for the sent event.
        self.apply_requests(outputs);
        self.ld_path.push(key);
        self.process_event(outputs, event);
        self.ld_path.pop();
        true
    }

    /// Pause (false) or resume (true). A release while paused reaches no binding, so a vJoy
    /// or Logical Device button hold from before would stay behind: they are forgotten, and
    /// the next release lets the button go.
    pub(super) fn set_active(&mut self, outputs: &mut Outputs, active: bool) {
        // A timer may press during a Pause (Tempo's long action), so a Resume forgets too.
        if self.active != active {
            outputs.forget_vjoy_holds();
            self.logical.forget_holds();
        }
        self.active = active;
    }

    pub(super) fn apply(&mut self, outputs: &mut Outputs, request: Request) {
        let cause = if request.is_mode() {
            self.pending_cause.take()
        } else {
            None
        };
        let current = self.modes.current().to_owned();
        let held_before = self.modes_held();
        let changed = match request {
            Request::Cause(cause) => {
                self.pending_cause = Some(cause);
                false
            }
            Request::SwitchMode(name) => self.modes.switch_to(Mode::new(&name, Some(&current))),
            Request::TemporaryMode(name) => self.modes.temporary(Mode::new(&name, Some(&current))),
            Request::PreviousMode => self.modes.previous(),
            Request::UnwindMode => self.modes.unwind(),
            Request::ReleaseTemporary(name) => self.modes.release_temporary(&name),
            Request::CycleModes(modes) => self.modes.cycle(&modes),
            Request::Cycle(sequence) => self.modes.cycle_sequence(&mut lock(&sequence.0)),
            Request::Pause => {
                self.set_active(outputs, false);
                false
            }
            Request::Resume => {
                self.set_active(outputs, true);
                false
            }
            Request::ToggleActive => {
                self.set_active(outputs, !self.active);
                false
            }
            Request::VJoyFailed(reason) => {
                if self.active {
                    self.set_active(outputs, false);
                    log::error!(target: "system", "Profile paused, vJoy failed: {reason}");
                    if let Some(error) = &self.error {
                        error("Error encountered with vJoy.", &reason);
                    }
                }
                false
            }
            Request::LoadProfile(path) => {
                self.profile_loads.push(path);
                false
            }
        };
        if changed {
            let new = self.modes.current().to_owned();
            self.fire_mode_watchers(&current, &new);
            // A request that leaves the mode and its held mark as they were makes no
            // record, so no pill (04 S101, user 2026-12-20: answer a).
            if new != current || self.modes_held() != held_before {
                self.note_mode_change(current, cause);
            }
        }
    }

    /// The mode the program is in is a temporary one (the top of the mode stack).
    fn modes_held(&self) -> bool {
        self.modes.stack().last().is_some_and(|m| m.is_temporary)
    }

    /// The record of the change just made to the current mode (04 S101). Held while the mode
    /// the program is in is a temporary one (the top of the mode stack, 04 S102: the
    /// runtime's stack decides): a Switch made while a Temporary button is down is not held.
    pub(super) fn note_mode_change(&mut self, previous: String, cause: Option<ModeCause>) {
        self.mode_changes.push(mode_notice::ModeChange {
            mode: self.modes.current().to_owned(),
            previous,
            held: self.modes_held(),
            cause,
            at_ms: mode_notice::now_ms(),
        });
    }

    /// `ModeChangeActions.fire`: each watch in turn; one that returns true (or panics,
    /// logged) is done and goes.
    fn fire_mode_watchers(&mut self, old_mode: &str, new_mode: &str) {
        if self.mode_watchers.is_empty() {
            return;
        }
        let change = ModeChange {
            old_mode,
            new_mode,
            lookup: &self.lookup,
        };
        self.mode_watchers.retain_mut(|(key, watcher)| {
            match panic::catch_unwind(AssertUnwindSafe(|| watcher(&change))) {
                Ok(done) => !done,
                Err(payload) => {
                    let text = panic_text(&*payload);
                    log::error!(
                        target: "system",
                        "Mode change callback for {} {} failed: {text}",
                        key.0,
                        key.1.identifier
                    );
                    false
                }
            }
        });
    }

    /// The requests a binding made, after it ran. Each mode request carries the
    /// [`Request::Cause`] its asker put before it (Change Mode, a script); none, no cause.
    pub(super) fn apply_requests(&mut self, outputs: &mut Outputs) {
        for request in self.requests.take() {
            self.apply(outputs, request);
        }
    }

    pub(super) fn centre_readers(&mut self, outputs: &mut Outputs, device_guid: &str) {
        let guid = normalize_guid(device_guid);
        let mode = self.modes.current().to_owned();
        let mut axes: Vec<(String, u32)> = self
            .lookup
            .get(&mode)
            .into_iter()
            .flat_map(|table| table.keys())
            .filter(|key| key.input_type == InputType::JoystickAxis)
            .filter_map(|key| match key.identifier {
                InputId::Index(index) => Some((key.device_guid.clone(), index)),
                InputId::Key { .. } => None,
            })
            .collect();
        axes.sort();
        for (device, index) in axes {
            let value = self.inputs.axis_value(&device, &ControlId::Index(index));
            let mut event = Event::new(
                InputType::JoystickAxis,
                InputId::Index(index),
                &device,
                InputValue::Axis(value),
            );
            event.mode = mode.clone();
            for cb in self.matching(&event) {
                let CallbackKind::Start(start) = &self.callbacks[cb].kind else {
                    continue;
                };
                let Some(walk) = self.walk_for(cb, &event) else {
                    continue;
                };
                let links = std::sync::Arc::clone(&start.links);
                self.centre_from(outputs, &links, &event, &guid, &walk);
                self.apply_requests(outputs);
            }
        }
        self.forget_holds_of_axis_buttons(outputs, &guid);
    }

    /// An axis used as a button whose stick is unplugged while inside its range sends no
    /// release (02 S28) and goes on holding its vJoy button, so no other input's release
    /// frees it: when one is down, every vJoy button hold is forgotten (the buttons stay as
    /// they are; the next release lets go). A latched Smart Toggle stays on.
    fn forget_holds_of_axis_buttons(&mut self, outputs: &mut Outputs, guid: &str) {
        let down = self
            .lookup
            .values()
            .flat_map(|table| table.iter())
            .filter(|(key, _)| key.input_type == InputType::JoystickAxis && key.device_guid == guid)
            .flat_map(|(_, &list)| self.lists[list].iter())
            .any(|&cb| {
                matches!(
                    &self.callbacks[cb].kind,
                    CallbackKind::Virtual { button, .. } if button.is_down()
                )
            });
        if down {
            outputs.forget_vjoy_holds();
            self.logical.forget_holds();
        }
    }

    pub(super) fn process_event(&mut self, outputs: &mut Outputs, mut event: Event) {
        let current = self.modes.current();
        // A virtual button of the press mode reaches the current mode (06 S38d).
        if event.mode.is_empty()
            || (event.event_type == InputType::VirtualButton && event.mode != current)
        {
            event.mode = current.to_owned();
        }
        let natives = self.matching(&event);
        // Input Monitor (Live Log Reader): read-only, one check when off.
        if let Some(tap) = self.monitor.as_ref().filter(|tap| tap.enabled()) {
            let matched: Vec<MonitorBinding> = natives
                .iter()
                .map(|&cb| self.callbacks[cb].monitor.clone())
                .collect();
            tap.record(&event, &matched, !self.active);
        }
        // Trace tab (D-01-TRACE): outputs written from here on belong to this input.
        let traced = self.trace_ticked(&event);
        if let Some((device, kind, index)) = traced {
            self.trace_wiring(&event, device, kind, index, &natives);
        }
        // Path row (06 S196): one check while cleared, nothing built.
        let mut path = self.path_begin(traced, &event);
        let before = std::mem::replace(&mut self.recording, path.is_some());
        self.run_callbacks(outputs, &event, &natives, path.as_mut().map(|(b, _)| b));
        self.recording = before;
        if let Some((builder, held)) = path {
            self.path_end(builder, &event, &held);
        }
        if traced.is_some() {
            trace::end_input();
        }
    }

    /// A reason record for this input: while the Path row and the control are selected (axes
    /// at the axis rate limit), or while an observer wants every record. With the observers an
    /// axis event is inside the rate window of (`held`), the record is built too but kept as
    /// that window's newest, and given to them when the window ends (06 S203), so the last one
    /// carries the values each box passed on and its time (16 S110, S112). With no observer
    /// that wants records (the Binding Flow Editor closed, S202) nothing changes: only the Path
    /// row's own rate check.
    pub(super) fn path_begin(
        &mut self,
        traced: Option<(trace::DeviceKey, trace::Kind, u32)>,
        event: &Event,
    ) -> Option<(PathBuilder, Vec<usize>)> {
        let line =
            traced.is_some_and(|(device, kind, index)| self.path_row_due(device, kind, index));
        let wanted = self.observers.get().wants_path() && !is_refresh(event);
        if !line && !wanted {
            return None;
        }
        let held = if wanted {
            self.axis_hold(event)
        } else {
            Vec::new()
        };
        Some((PathBuilder::new(self.run_scope.clock(), line), held))
    }

    /// The observers whose axis rate window this axis event is inside (`held`): their record is
    /// kept as the window's newest and sent when it ends. A window that now holds its first
    /// event gets one Run timer for its end, so the newest record is sent even if nothing else
    /// runs (06 S203). One owner for a first record and a later one (a box's timer send).
    fn axis_hold(&mut self, event: &Event) -> Vec<usize> {
        let mut held = Vec::new();
        let mut arm: Vec<(WindowKey, Duration)> = Vec::new();
        if let (InputType::JoystickAxis, InputId::Index(axis)) =
            (event.event_type, event.identifier)
        {
            let now = self.run_scope.clock().monotonic();
            let windows = &mut self.axis_windows;
            self.observers.get().each(|o| {
                let Some(rate) = o.axis_rate().filter(|_| o.wants_path()) else {
                    return;
                };
                let key = (observer_key(o), event.device_guid.clone(), axis);
                let window = windows.entry(key.clone()).or_insert(AxisWindow {
                    last: None,
                    every: interval(rate),
                    held: false,
                    newest: None,
                    end: None,
                });
                window.every = interval(rate);
                match window.last {
                    Some(last) if now.saturating_sub(last) < window.every => {
                        // Its end is armed already when an event was held: this event's
                        // record replaces that one's.
                        if !std::mem::replace(&mut window.held, true) {
                            arm.push((key, window.every - now.saturating_sub(last)));
                        }
                        held.push(observer_key(o));
                    }
                    _ => {
                        // A new window. The last one's end goes with it: its timer may be due
                        // and not run yet, as this event was handled first.
                        if let Some(end) = window.end.take() {
                            end.cancel();
                        }
                        window.last = Some(now);
                        window.held = false;
                        window.newest = None;
                    }
                }
            });
        }
        for (key, left) in arm {
            self.arm_axis_window(key, left);
        }
        held
    }

    /// The record of the sending box's later send (a Wait, Tempo, Double Tap or Axis
    /// Delta timer, 06 S196), when one is wanted: its event's PATH
    /// line while its control is selected, or an observer that wants every record. `round`:
    /// round n of its loop (16 S108); None for a plain delay's send or a loop's closing release.
    pub(in crate::wiring) fn later_record(
        &mut self,
        event: &Event,
        round: Option<u32>,
    ) -> Option<(PathBuilder, Vec<usize>)> {
        let traced = self.trace_ticked(event);
        let line =
            traced.is_some_and(|(device, kind, index)| self.path_row_due(device, kind, index));
        let wanted = self.observers.get().wants_path() && !is_refresh(event);
        if !line && !wanted {
            return None;
        }
        // An axis event's later record is inside the same rate window as its first (06 S203).
        let held = if wanted {
            self.axis_hold(event)
        } else {
            Vec::new()
        };
        Some((
            PathBuilder::later(self.run_scope.clock(), line, round),
            held,
        ))
    }

    /// The Path row is selected and, for an axis, its last PATH line is older than the axis
    /// rate allows (01 S148).
    fn path_row_due(&mut self, device: trace::DeviceKey, kind: trace::Kind, index: u32) -> bool {
        let tracer = self.trace_tap.tracer();
        if !tracer.row_on(trace::Row::Path) {
            return false;
        }
        if kind != trace::Kind::Axis {
            return true;
        }
        let interval = Duration::from_secs_f64(1.0 / tracer.axis_rate().max(0.1));
        let now = self.run_scope.clock().monotonic();
        match self.path_axis_last.get(&(device, index)) {
            Some(last) if now.saturating_sub(*last) < interval => false,
            _ => {
                self.path_axis_last.insert((device, index), now);
                true
            }
        }
    }

    /// The record built: its PATH line (when the row asked for it), then the observers. Those
    /// it is inside the axis rate window of (`held`) get it when the window ends, unless a
    /// newer event's record replaces it first (06 S203).
    pub(in crate::wiring) fn path_end(
        &mut self,
        builder: PathBuilder,
        event: &Event,
        held: &[usize],
    ) {
        let line = builder.line();
        let record = builder.finish(self, event);
        if line {
            path_record::write_line(&self.trace_tap.tracer(), &record);
        }
        if is_refresh(event) {
            return;
        }
        self.observers.get().each(|o| {
            if !held.contains(&observer_key(o)) {
                o.path(&record);
            }
        });
        let InputId::Index(axis) = event.identifier else {
            return;
        };
        for &observer in held {
            let key = (observer, event.device_guid.clone(), axis);
            // A window that a later event started anew meanwhile sent a newer record already.
            if let Some(window) = self.axis_windows.get_mut(&key).filter(|w| w.held) {
                window.newest = Some(record.clone());
            }
        }
    }

    /// The one Run timer for the end of the axis rate window `key`, `left` from now (06 S203).
    fn arm_axis_window(&mut self, key: WindowKey, left: Duration) {
        let fired = key.clone();
        let end = self
            .run_scope
            .timer("axis window", left, AtStop::Cancel, move |ctx| {
                ctx.dispatch.flush_axis_window(&fired);
            });
        if let Some(window) = self.axis_windows.get_mut(&key) {
            window.end = Some(end);
        }
    }

    /// The end of a path observer's axis rate window (06 S203), from its Run timer on the
    /// input thread: an axis that moved inside it, and not since, gets the record its newest
    /// move built when it ran (16 S110, S112), and the next window starts now.
    fn flush_axis_window(&mut self, key: &WindowKey) {
        let now = self.run_scope.clock().monotonic();
        let Some(window) = self.axis_windows.get_mut(key) else {
            return;
        };
        // A timer taken due before an event started a new window (a Logical Device send of an
        // earlier timer of the same round): that window's own timer, still set, ends it.
        if window.end.as_ref().is_some_and(ActionTimer::is_alive) {
            return;
        }
        window.end = None;
        window.held = false;
        let Some(record) = window.newest.take() else {
            return;
        };
        window.last = Some(now);
        self.observers.get().each(|o| {
            if observer_key(o) == key.0 {
                o.path(&record);
            }
        });
    }

    /// `trace_ticked`: the stick input's (device, kind, index) when tracing is on and it is
    /// selected, or an OSC input while the OSC Inputs area is selected.
    fn trace_ticked(&self, event: &Event) -> Option<(trace::DeviceKey, trace::Kind, u32)> {
        let tracer = self.trace_tap.tracer();
        if !tracer.enabled() {
            return None;
        }
        let kind = match event.event_type {
            InputType::JoystickAxis => trace::Kind::Axis,
            InputType::JoystickButton => trace::Kind::Button,
            InputType::JoystickHat => trace::Kind::Hat,
            _ => return None,
        };
        let InputId::Index(index) = event.identifier else {
            return None;
        };
        let device = trace::parse_uuid(&event.device_guid)?;
        (tracer.ticked(device, kind, index) || tracer.osc_input_on(device))
            .then_some((device, kind, index))
    }

    /// `EventHandler._trace_wiring`: marks the input and writes "claimed · mode M · ran ...".
    fn trace_wiring(
        &self,
        event: &Event,
        device: trace::DeviceKey,
        kind: trace::Kind,
        index: u32,
        natives: &[usize],
    ) {
        trace::begin_input(device, kind, index);
        let bindings: Vec<MonitorBinding> = natives
            .iter()
            .map(|&cb| self.callbacks[cb].monitor.clone())
            .collect();
        let texts = match &self.monitor {
            Some(tap) => tap.callback_texts(&bindings),
            None => plain_texts(&bindings),
        };
        let ran: Vec<String> = texts.into_iter().filter(|t| !t.is_empty()).collect();
        let done = if !ran.is_empty() {
            format!("ran {}", ran.join("; "))
        } else if !natives.is_empty() {
            "ran script".to_owned()
        } else if !self.active {
            "paused".to_owned()
        } else {
            "no actions".to_owned()
        };
        self.trace_tap.tracer().wiring(
            device,
            kind,
            index,
            &format!("claimed · mode {} · {done}", event.mode),
            || self.trace_tap.label(device, kind, index),
        );
    }

    /// The bindings of the event's control in its mode that run now: every one while the
    /// profile runs; while it is paused, those with a box that keeps running (16 S40), and the
    /// one whose release ends a Hold loop (16 S39).
    fn matching(&self, event: &Event) -> Vec<usize> {
        let Some(&list) = self
            .lookup
            .get(&event.mode)
            .and_then(|table| table.get(&event.key()))
        else {
            return Vec::new();
        };
        self.lists[list]
            .iter()
            .copied()
            .filter(|&cb| self.active || self.walk_for(cb, event).is_some())
            .collect()
    }

    fn run_callbacks(
        &mut self,
        outputs: &mut Outputs,
        event: &Event,
        natives: &[usize],
        mut path: Option<&mut PathBuilder>,
    ) {
        let key = event.key();
        let mut still = Vec::new();
        for (mode, cb) in self.pending.remove(&key).unwrap_or_default() {
            if natives.contains(&cb) {
                continue;
            }
            if self.walk_for(cb, event).is_none() {
                still.push((mode, cb));
                continue;
            }
            let probe = path.as_deref().map(PathBuilder::call_begin);
            let result = self.call(outputs, cb, event, ModeType::Foreign);
            if let (Some(builder), Some(probe)) = (path.as_deref_mut(), probe) {
                builder.call_end(self, cb, probe, &result);
            }
            match result {
                Ok(_) => {
                    if self.callback_waits(cb) {
                        still.push((mode, cb));
                    }
                }
                Err(text) => {
                    log::error!(target: "system", "A release action for {event} failed: {text}");
                }
            }
        }
        for &cb in natives {
            let probe = path.as_deref().map(PathBuilder::call_begin);
            let result = self.call(outputs, cb, event, ModeType::Native);
            if let (Some(builder), Some(probe)) = (path.as_deref_mut(), probe) {
                builder.call_end(self, cb, probe, &result);
            }
            match result {
                Ok(_) => {
                    if self.callback_waits(cb) {
                        still.push((event.mode.clone(), cb));
                    }
                }
                Err(text) => {
                    // One failing binding doesn't stop the others.
                    log::error!(target: "system", "An action for {event} failed: {text}");
                }
            }
        }
        if !still.is_empty() {
            self.pending.insert(key, still);
        }
    }

    /// A binding still needs the event that ends its activation (06 S38): a box it reaches
    /// waits for it, or its axis or hat used as a button is down.
    fn callback_waits(&self, cb: usize) -> bool {
        match &self.callbacks[cb].kind {
            CallbackKind::Start(start) => self.reach_waits_for_end(&start.reach),
            CallbackKind::Virtual { button, .. } => button.is_down(),
        }
    }

    /// Runs one binding (`CallbackObject.__call__`): its start's connections in order, each
    /// box on its own (16 S19, S22), or an axis or hat used as a button. An event that is no
    /// input is an error.
    fn call(
        &mut self,
        outputs: &mut Outputs,
        cb: usize,
        event: &Event,
        mode_type: ModeType,
    ) -> std::result::Result<bool, String> {
        let Some(walk) = self.walk_for(cb, event) else {
            return Ok(false);
        };
        // A cut binding (a detached gate leader) runs nothing; its record says why.
        if let CallbackKind::Start(StartRun {
            cut: Some(gate), ..
        }) = &self.callbacks[cb].kind
        {
            let gate = *gate;
            path_record::note_reason(|| Reason::GateDetached { gate });
            return Ok(true);
        }
        let mut event = event.clone();
        if mode_type == ModeType::Foreign && event.event_type == InputType::JoystickHat {
            // The press mode's binding is centred (06 S38c).
            event.value = InputValue::Hat(HatDirection::Center);
        }
        let emitted = match &mut self.callbacks[cb].kind {
            CallbackKind::Start(start) => Err(std::sync::Arc::clone(&start.links)),
            CallbackKind::Virtual {
                button, template, ..
            } => {
                let mut states = button.update(&event);
                if mode_type == ModeType::Foreign {
                    // From the press mode only the release goes on (06 S38a, S38d).
                    states.retain(|pressed| !pressed);
                }
                Ok(states
                    .into_iter()
                    .map(|pressed| {
                        let mut e = template.clone();
                        e.value = InputValue::Button(pressed);
                        e
                    })
                    .collect::<Vec<Event>>())
            }
        };
        let emitted = match emitted {
            Ok(events) => events,
            Err(links) => {
                let value = Value::new(generate_value(&event)?, mode_type);
                // Logical Device sends run inside, before the next box.
                self.run_start(outputs, &links, &event, value, &walk);
                let binding = &self.binding_ids[cb];
                self.observers.get().each(|o| o.binding_ran(binding));
                self.release_came(cb, &event);
                Vec::new()
            }
        };
        self.apply_requests(outputs);
        for virtual_event in emitted {
            self.process_event(outputs, virtual_event);
        }
        Ok(true)
    }
}

/// One path observer's rate window on one axis (06 S203).
pub(super) struct AxisWindow {
    /// When it last got a record of this axis.
    last: Option<Duration>,
    every: Duration,
    /// An event inside the window is held for its end (its record is built as it runs).
    held: bool,
    /// The record of the newest event held, not yet given: a real run's, with each box's
    /// values and times (16 S110, S112).
    newest: Option<PathRecord>,
    /// The Run timer for the window's end, set while an event is held: one for each window,
    /// however many events come inside it.
    end: Option<ActionTimer>,
}

/// (observer, device, axis).
type WindowKey = (usize, String, u32);

pub(super) type AxisWindows = HashMap<WindowKey, AxisWindow>;

/// An axis value the program sent itself when the Run started or the mode changed (Options'
/// refresh settings, 16 S112): it reaches the wiring, but no observer gets its record, so the
/// editor's chart and the status bar don't light for it. Only the refresh makes a synthetic
/// axis event.
fn is_refresh(event: &Event) -> bool {
    event.synthetic && event.event_type == InputType::JoystickAxis
}

/// An observer as the rate windows know it: where it lives (it is shared, so it stays put).
fn observer_key(observer: &dyn RunObserver) -> usize {
    std::ptr::from_ref(observer).cast::<()>().addr()
}

/// The time between two records at `rate` a second (Trace's range, 0.1-50, 01 S148).
fn interval(rate: f64) -> Duration {
    Duration::from_secs_f64(1.0 / rate.clamp(0.1, 50.0))
}

/// `CallbackObject._generate_values`: axis and hat give their value, buttons and keys their
/// pressed state; anything else is an error.
pub(super) fn generate_value(event: &Event) -> std::result::Result<InputValue, String> {
    match event.event_type {
        InputType::JoystickAxis
        | InputType::JoystickHat
        | InputType::JoystickButton
        | InputType::Keyboard
        | InputType::VirtualButton => Ok(event.value),
        InputType::Mouse | InputType::Invalid => Err("Invalid event type".into()),
    }
}

/// "<device> <type> <id> (<mode>)" for the log (`code_runner._where`) and the load's warning
/// (16 S6): `device_guid` normalised ([`normalize_guid`]), a key as `(scan, extended)`.
pub(crate) fn describe_input(
    profile: &Profile,
    device_guid: &str,
    input_type: InputType,
    identifier: impl std::fmt::Display,
    mode: &str,
) -> String {
    let device = device_name(profile, device_guid);
    format!("{device} {} {identifier} ({mode})", input_type.name())
}

/// The profile's name for a device; its GUID when the profile lists none.
pub(super) fn device_name<'a>(profile: &'a Profile, device_guid: &'a str) -> &'a str {
    profile
        .devices
        .iter()
        .find(|d| normalize_guid(&d.device_id) == device_guid)
        .map_or(device_guid, |d| d.device_name.as_str())
}
