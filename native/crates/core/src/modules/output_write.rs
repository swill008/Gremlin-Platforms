// SPDX-License-Identifier: GPL-3.0-only

//! The output module writes: vJoy values and buttons, Xbox values, and their trace lines.

use std::time::Duration;

use super::claims::{kind_of, Claim, Kind};
use super::notices::Notice;
use super::output::{OpenError, OutputModule, WriteOutcome, KEEP_ALIVE};
use crate::event::{HatDirection, InputType, InputValue};
use crate::output::{VJoyHold, VJoyWrite, VJoyWriter, XboxTarget, XboxValue, XboxWriter};
use crate::run_scope::AtStop;
use crate::sync::lock;
use crate::trace;

impl OutputModule {
    /// Opens the device for Gremlin if it isn't held (`output._open_vjoy`); false if that
    /// fails. After a failure it is tried again every few seconds, not on every write.
    /// A held device arms its keep-alive when the option is on and none is alive (the
    /// option applies at the next write or Run start).
    pub(super) fn open_vjoy(&self, vjoy_id: u32) -> bool {
        if self.vjoy_held(vjoy_id) {
            self.arm_keep_alive(vjoy_id, None, KEEP_ALIVE);
            return true;
        }
        if self.vjoy.driver_found() && !self.vjoy.listed(vjoy_id) {
            // Turned off in the vJoy configuration tool: never asked to open (the driver
            // logs each try); said once per Run (06 S47).
            let newly_off = {
                let mut state = lock(&self.state);
                state.open_failed.remove(&vjoy_id);
                state.vjoy_off.insert(vjoy_id)
            };
            if newly_off {
                self.notify_cant_send();
            }
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("vjoy-off {vjoy_id}"),
                &format!(
                    "Output blocked: vJoy {vjoy_id} is not available (the vJoy driver doesn't list it)."
                ),
            );
            return false;
        }
        let now = self.now();
        let back_on = lock(&self.state).vjoy_off.remove(&vjoy_id);
        if back_on {
            self.notify_cant_send();
        }
        if lock(&self.state)
            .failed_at
            .get(&vjoy_id)
            .is_some_and(|&at| now.saturating_sub(at) < VJOY_RETRY)
        {
            return false;
        }
        match self.vjoy.acquire(vjoy_id) {
            Ok(()) => {
                let mut state = lock(&self.state);
                if state.failed_at.remove(&vjoy_id).is_some() {
                    log::info!(target: "system", "vJoy {vjoy_id} opened");
                }
                state.open_failed.remove(&vjoy_id);
                state.held.insert(vjoy_id);
                state.last_active.insert(vjoy_id, now);
                // Acquiring a device counts as a write (12 S42).
                self.note_write(&mut state);
                drop(state);
                self.arm_keep_alive(vjoy_id, None, KEEP_ALIVE);
                true
            }
            Err(error) => {
                let tell = {
                    let mut state = lock(&self.state);
                    state.failed_at.insert(vjoy_id, now);
                    let message = match &error {
                        OpenError::Busy(_) => format!(
                            "vJoy {vjoy_id} is in use by another program. Its outputs won't move until that program lets it go."
                        ),
                        OpenError::Failed(text) => format!("vJoy {vjoy_id} unavailable: {text}"),
                    };
                    Self::log_once(&mut state, format!("vjoy-open {vjoy_id}"), &message);
                    if matches!(error, OpenError::Failed(_)) {
                        state.open_failed.insert(vjoy_id, message);
                    } else {
                        state.open_failed.remove(&vjoy_id);
                    }
                    matches!(error, OpenError::Busy(_)) && state.told_busy.insert(vjoy_id)
                };
                if tell {
                    self.notify(&Notice::Error {
                        title: format!("vJoy {vjoy_id} is in use by another program."),
                        detail: "Its outputs won't move until that program lets it go.".to_owned(),
                    });
                }
                false
            }
        }
    }

    /// A busy vJoy was told about this Run (the window's notice reads it).
    #[cfg(test)]
    pub fn vjoy_busy_told(&self, vjoy_id: u32) -> bool {
        lock(&self.state).told_busy.contains(&vjoy_id)
    }

    /// Sends a value to a claimed vJoy output (`output.write_vjoy`), whoever holds it: a
    /// button let go here is let go for its holders too.
    pub fn write_vjoy_outcome(&self, vjoy_id: u32, write: VJoyWrite) -> WriteOutcome {
        {
            let mut state = lock(&self.state);
            if let VJoyWrite::Button(button, false) = write {
                state.holds.overrule(vjoy_id, button);
            }
            state.values.overrule(vjoy_id, write);
        }
        self.send_vjoy(vjoy_id, write)
    }

    /// Map to vJoy's hat direction or axis end from a button
    /// ([`VJoyWriter::hold_vjoy_value`]). The state lock is never held over the write.
    fn hold_value(&self, vjoy_id: u32, hold: VJoyHold, source: u64, pressed: bool) -> bool {
        let write = {
            let mut state = lock(&self.state);
            if pressed {
                Some(state.values.press(vjoy_id, hold, source))
            } else {
                state.values.release(vjoy_id, hold, source)
            }
        };
        let Some(write) = write else {
            return true;
        };
        let written = self.send_vjoy(vjoy_id, write) == WriteOutcome::Written;
        if pressed && !written {
            lock(&self.state).values.unpress(vjoy_id, hold, source);
        }
        written
    }

    /// Map to vJoy's button ([`VJoyWriter::hold_vjoy_button`]). The state lock is never held
    /// over the write.
    fn hold_button(&self, vjoy_id: u32, button: u32, source: u64, pressed: bool) -> bool {
        if !pressed {
            let let_go = lock(&self.state).holds.release(vjoy_id, button, source);
            if !let_go {
                return true;
            }
        }
        let written =
            self.send_vjoy(vjoy_id, VJoyWrite::Button(button, pressed)) == WriteOutcome::Written;
        if pressed {
            lock(&self.state)
                .holds
                .press(vjoy_id, button, source, written);
        }
        written
    }

    /// Why this vJoy device couldn't be opened, if the driver failed.
    pub(super) fn open_failure(&self, vjoy_id: u32) -> Option<String> {
        let reason = lock(&self.state).open_failed.get(&vjoy_id).cloned()?;
        // Turned off since: missing, not failing. Held by another program since: in use.
        (!self.vjoy_turned_off(vjoy_id) && !self.vjoy.held_elsewhere(vjoy_id)).then_some(reason)
    }

    /// The driver runs and no longer lists this device (turned off in the vJoy configuration).
    fn vjoy_turned_off(&self, vjoy_id: u32) -> bool {
        self.vjoy.driver_found() && !self.vjoy.listed(vjoy_id)
    }

    /// The driver failure a read of this claimed output meets: its device couldn't be opened
    /// (a read never tries to). None for an output that is missing, not claimed or in use by
    /// another program: it reads neutral (06 S48).
    pub fn vjoy_failure(&self, vjoy_id: u32, input_type: InputType, id: u32) -> Option<String> {
        let reason = self.open_failure(vjoy_id)?;
        let kind = kind_of(input_type).filter(|k| *k != Kind::Key)?;
        self.vjoy_allows(vjoy_id, kind, id).then_some(reason)
    }

    /// The driver failure behind a write's outcome, if it is one.
    pub(super) fn write_failure(&self, vjoy_id: u32, outcome: &WriteOutcome) -> Option<String> {
        let WriteOutcome::Failed(text) = outcome else {
            return None;
        };
        if !self.vjoy_held(vjoy_id) {
            return self.open_failure(vjoy_id);
        }
        // Turned off in the vJoy configuration, or taken by another program, while the Run
        // goes: missing or in use, not failing.
        (!self.vjoy_turned_off(vjoy_id) && !self.vjoy.held_elsewhere(vjoy_id)).then(|| text.clone())
    }

    /// The write, then its OUTPUT (or BLOCKED) trace line for a selected current input.
    fn send_vjoy(&self, vjoy_id: u32, write: VJoyWrite) -> WriteOutcome {
        let outcome = self.write_vjoy_inner(vjoy_id, write);
        self.trace_output(vjoy_id, write, &outcome);
        outcome
    }

    /// `trace.output(vjoy_id, kind, id, value, result)`.
    fn trace_output(&self, vjoy_id: u32, write: VJoyWrite, outcome: &WriteOutcome) {
        let (kind, index, value) = match write {
            VJoyWrite::Axis(n, v) => (trace::Kind::Axis, n, trace::Value::Axis(v)),
            VJoyWrite::Button(n, on) => (trace::Kind::Button, n, trace::Value::Button(on)),
            VJoyWrite::Hat(n, direction) => (
                trace::Kind::Hat,
                n,
                trace::Value::Text(format!("HatDirection.{direction:?}")),
            ),
        };
        let result = match outcome {
            WriteOutcome::Written => "written".to_owned(),
            WriteOutcome::NotRunning => "blocked (not running)".to_owned(),
            WriteOutcome::NotClaimed => {
                format!("blocked (not claimed by the vJoy {vjoy_id} module)")
            }
            WriteOutcome::Missing(text) => format!("missing ({text})"),
            WriteOutcome::Failed(text) => format!("failed: {text}"),
        };
        let name = output_trace_name(kind, index);
        self.tap.with(|tracer, labeler| {
            // Timing probes (01 S179): the first output write of the event (t5).
            tracer.timing_output();
            if !tracer.enabled() {
                return;
            }
            let w = trace::OutputWrite {
                vjoy_id,
                kind,
                index,
                value: &value,
                name: &name,
                result: &result,
            };
            tracer.output(&w, || match trace::current_input() {
                Some((device, kind, index)) => labeler(device, kind, index),
                None => String::new(),
            });
        });
    }

    /// `output._write_vjoy`.
    fn write_vjoy_inner(&self, vjoy_id: u32, write: VJoyWrite) -> WriteOutcome {
        if !lock(&self.state).sending {
            log::debug!(target: "system", "Output not sent: no profile is running.");
            return WriteOutcome::NotRunning;
        }
        let (kind, id) = match write {
            VJoyWrite::Axis(n, _) => (Kind::Axis, n),
            VJoyWrite::Button(n, _) => (Kind::Button, n),
            VJoyWrite::Hat(n, _) => (Kind::Hat, n),
        };
        if !self.vjoy_allows(vjoy_id, kind, id) {
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("vjoy {vjoy_id} {} {id}", kind.name()),
                &format!(
                    "Output blocked: vJoy {vjoy_id} {} {id} is not claimed by its output \
                     module. Claim it on the vJoy {vjoy_id} output module to use it.",
                    kind.name()
                ),
            );
            return WriteOutcome::NotClaimed;
        }
        if !self.open_vjoy(vjoy_id) {
            if lock(&self.state).vjoy_off.contains(&vjoy_id) {
                return WriteOutcome::Missing(format!("vJoy {vjoy_id} is not available"));
            }
            return WriteOutcome::Failed(format!("vJoy {vjoy_id} not open"));
        }
        if !self.vjoy.has(vjoy_id, kind, id) {
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("vjoy-missing {vjoy_id} {} {id}", kind.name()),
                &format!(
                    "Output blocked: vJoy {vjoy_id} has no {} {id}.",
                    kind.name()
                ),
            );
            return WriteOutcome::Missing(format!("vJoy {vjoy_id} has no {} {id}", kind.name()));
        }
        if let Err(error) = self.vjoy.write(vjoy_id, write) {
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("vjoy-error {vjoy_id} {} {id}", kind.name()),
                &format!("vJoy write failed: {error}"),
            );
            return WriteOutcome::Failed(error);
        }
        let now = self.now();
        let mut state = lock(&self.state);
        state.last_active.insert(vjoy_id, now);
        state.taps.entry(vjoy_id).or_default().mark(write);
        self.note_write(&mut state);
        WriteOutcome::Written
    }

    /// `output._linear_axis_id`: the axis id at this place in the device's axis list (1 =
    /// the first axis); `None` when there is none or no axis of the device is claimed (the
    /// device then stays closed).
    pub fn linear_axis_id(&self, vjoy_id: u32, linear_index: u32) -> Option<u32> {
        if self.vjoy_claim(vjoy_id).axes.is_empty() || !self.open_vjoy(vjoy_id) {
            return None;
        }
        self.vjoy.axis_at(vjoy_id, linear_index)
    }

    /// `output.write_vjoy_axis_linear`: writes an axis given by its position in the axis
    /// list (1 = first axis). A device is opened only for a claimed axis (S49, S51).
    pub fn write_vjoy_axis_linear(&self, vjoy_id: u32, linear_index: u32, value: f64) -> bool {
        let Some(axis) = self.linear_axis_id(vjoy_id, linear_index) else {
            return false;
        };
        self.write_vjoy_outcome(vjoy_id, VJoyWrite::Axis(axis, value)) == WriteOutcome::Written
    }

    /// A claimed vJoy output's value now; neutral when unclaimed, missing or not held: a
    /// read never opens a device (`output.vjoy_value`, 06 Q16).
    pub fn vjoy_value(&self, vjoy_id: u32, input_type: InputType, id: u32) -> InputValue {
        let neutral = match input_type {
            InputType::JoystickAxis => InputValue::Axis(0.0),
            InputType::JoystickHat => InputValue::Hat(HatDirection::Center),
            _ => InputValue::Button(false),
        };
        let Some(kind) = kind_of(input_type).filter(|k| *k != Kind::Key) else {
            return neutral;
        };
        if !self.vjoy_allows(vjoy_id, kind, id)
            || !self.vjoy_held(vjoy_id)
            || !self.vjoy.has(vjoy_id, kind, id)
        {
            return neutral;
        }
        self.vjoy.value(vjoy_id, kind, id).unwrap_or(neutral)
    }

    /// Another program holds this vJoy, so the program can't use it (`output.vjoy_in_use_elsewhere`).
    pub fn vjoy_in_use_elsewhere(&self, vjoy_id: u32) -> bool {
        self.vjoy.held_elsewhere(vjoy_id)
    }

    /// The values of the claimed controls of a vJoy the program holds: axes (-1..1) then
    /// buttons (1.0 pressed, else 0.0), each only when the device has it. Empty when the
    /// program doesn't hold the device: a viewer never opens one (`output.vjoy_state`, hats
    /// not asked for).
    pub fn vjoy_state(&self, vjoy_id: u32, claim: &Claim) -> Vec<(Kind, u32, f64)> {
        if !self.vjoy_held(vjoy_id) {
            return Vec::new();
        }
        let mut state = Vec::new();
        for &axis in &claim.axes {
            if self.vjoy.has(vjoy_id, Kind::Axis, axis) {
                // A value the driver doesn't give is the axis's rest (`getattr(axis, "_value", 0.0)`).
                let value = match self.vjoy.value(vjoy_id, Kind::Axis, axis) {
                    Some(InputValue::Axis(v)) => v,
                    _ => 0.0,
                };
                state.push((Kind::Axis, axis, value));
            }
        }
        for &button in &claim.buttons {
            if self.vjoy.has(vjoy_id, Kind::Button, button) {
                let pressed = matches!(
                    self.vjoy.value(vjoy_id, Kind::Button, button),
                    Some(InputValue::Button(true))
                );
                state.push((Kind::Button, button, if pressed { 1.0 } else { 0.0 }));
            }
        }
        state
    }

    /// Buttons and hats of a held vJoy pressed since the last call, cleared by it, so a
    /// press and release between two reads still shows (`output.vjoy_taps`, S153). A hat
    /// is reported as (Kind::Hat, hat number): any non-centre direction written marks it,
    /// the direction itself is not kept. Empty when the program doesn't hold the device.
    pub fn vjoy_taps(&self, vjoy_id: u32) -> Vec<(Kind, u32)> {
        let mut state = lock(&self.state);
        if !state.held.contains(&vjoy_id) {
            return Vec::new();
        }
        let Some(taps) = state.taps.remove(&vjoy_id) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for bit in 0..128u32 {
            if taps.buttons & (1u128 << bit) != 0 {
                out.push((Kind::Button, bit + 1));
            }
        }
        for bit in 0..32u32 {
            if taps.hats & (1u32 << bit) != 0 {
                out.push((Kind::Hat, bit + 1));
            }
        }
        out
    }

    /// Sends a value to an Xbox control (`output.write_xbox`): a pass-through to ViGEm, to
    /// the pads Xbox Setup turned on while its Xbox output is on (06 S99), only while a Run
    /// sends (06 Q19); then its OUTPUT (or BLOCKED) trace line for a selected current input
    /// (06 S86, 09 S166).
    pub fn write_xbox_value(&self, pad_id: u32, target: XboxTarget, value: XboxValue) -> bool {
        let result = self.write_xbox_inner(pad_id, target, value);
        self.trace_xbox(pad_id, target, value, &result);
        result == "written"
    }

    /// The Xbox write; its result as the trace line says it (`written`, `blocked (...)`,
    /// `failed: ...`).
    fn write_xbox_inner(&self, pad_id: u32, target: XboxTarget, value: XboxValue) -> String {
        if !lock(&self.state).sending {
            return "blocked (not running)".to_owned();
        }
        if !self.xbox_output_on() {
            // 06 S99: nothing is sent while Xbox output is off; said once per Run.
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                "xbox-output-off".to_owned(),
                "Not sent: Xbox output is off in Xbox Setup",
            );
            return "blocked (Xbox output is off in Xbox Setup)".to_owned();
        }
        if !self.xbox_pads_on().contains(&pad_id) {
            let label = self.xbox_pad_label(pad_id);
            let mut state = lock(&self.state);
            Self::log_once(
                &mut state,
                format!("xbox-off {pad_id}"),
                &format!("Not sent: {label} is off in Xbox Setup"),
            );
            return format!("blocked ({label} is off in Xbox Setup)");
        }
        let was_plugged = self.xbox.plugged().contains(&pad_id);
        let result = self.xbox.apply(pad_id, target, value);
        let mut state = lock(&self.state);
        match result {
            Ok(()) => {
                self.note_write(&mut state);
                "written".to_owned()
            }
            Err(error) => {
                Self::log_once(
                    &mut state,
                    format!("xbox-error {pad_id}"),
                    &format!("Xbox pad {pad_id} write failed: {error}"),
                );
                drop(state);
                if !was_plugged && self.xbox.plugged().contains(&pad_id) {
                    // Plugged in, then the value failed: the plug counts (12 S42).
                    self.note_write(&mut lock(&self.state));
                }
                format!("failed: {error}")
            }
        }
    }

    /// `trace.output` for an Xbox write, as [`Self::trace_output`] is for a vJoy one.
    fn trace_xbox(&self, pad_id: u32, target: XboxTarget, value: XboxValue, result: &str) {
        self.tap.with(|tracer, labeler| {
            // Timing probes (01 S179): the first output write of the event (t5).
            tracer.timing_output();
            if !tracer.enabled() || trace::current_input().is_none() {
                return;
            }
            let shown = match value {
                XboxValue::Axis(v) => format!("{v:+.3}"),
                XboxValue::Button(on) => if on { "True" } else { "False" }.to_owned(),
                XboxValue::Hat(direction) => format!("HatDirection.{direction:?}"),
            };
            let pad = self.xbox_pad_label(pad_id);
            tracer.xbox_output(
                &pad,
                target.name(),
                &shown,
                result,
                || match trace::current_input() {
                    Some((device, kind, index)) => labeler(device, kind, index),
                    None => String::new(),
                },
            );
        });
    }

    // ---- Keep-alive (06 S54, S189) ----

    /// Arms the device's check `delay` from now (`output._arm_keep_alive`): one timer per
    /// device, a Run timer (Stop cancels it). `after` is the check re-arming itself; `None`
    /// arms one at an open, only while the option is on and none is alive.
    fn arm_keep_alive(&self, vjoy_id: u32, after: Option<u64>, delay: Duration) {
        let (scope, token) = {
            let mut state = lock(&self.state);
            if after.is_none() && !state.keep_alive_on {
                return;
            }
            if !state.held.contains(&vjoy_id) {
                return;
            }
            let current = state.keep_alive.get(&vjoy_id);
            match after {
                None if current.is_some_and(|(_, t)| t.is_alive()) => return,
                Some(token) if current.is_none_or(|(t, _)| *t != token) => return,
                _ => {}
            }
            let Some(scope) = state.scope.clone() else {
                return;
            };
            state.next_token += 1;
            (scope, state.next_token)
        };
        let me = self.clone();
        let timer = scope.timer(
            &format!("vJoy {vjoy_id} keep-alive"),
            delay,
            AtStop::Cancel,
            move |_| me.keep_alive_check(vjoy_id, token),
        );
        lock(&self.state).keep_alive.insert(vjoy_id, (token, timer));
    }

    /// Resets a held vJoy with no write for [`KEEP_ALIVE`], then checks again that long
    /// after its last write (`output._keep_alive_check`). A released device arms nothing.
    pub(super) fn keep_alive_check(&self, vjoy_id: u32, token: u64) {
        let idle = {
            let mut state = lock(&self.state);
            if !state.held.contains(&vjoy_id) {
                if state
                    .keep_alive
                    .get(&vjoy_id)
                    .is_some_and(|(t, _)| *t == token)
                {
                    state.keep_alive.remove(&vjoy_id);
                }
                return;
            }
            let last = state.last_active.get(&vjoy_id).copied().unwrap_or_default();
            self.now().saturating_sub(last)
        };
        let mut wait = KEEP_ALIVE;
        if idle >= KEEP_ALIVE {
            match self.vjoy.refresh(vjoy_id) {
                Ok(()) => {
                    let now = self.now();
                    let mut state = lock(&self.state);
                    state.last_active.insert(vjoy_id, now);
                    self.note_write(&mut state);
                    drop(state);
                    // The OUTPUT line, not tied to a selected input (06 S54).
                    self.tap
                        .with(|tracer, _| tracer.vjoy_keep_alive(vjoy_id, idle.as_secs_f64()));
                }
                Err(error) => {
                    log::error!(target: "system", "vJoy {vjoy_id} keep-alive failed: {error}");
                }
            }
        } else {
            // Never less than a little: a clock going back can't spin it.
            wait = (KEEP_ALIVE - idle).max(Duration::from_secs(1));
        }
        self.arm_keep_alive(vjoy_id, Some(token), wait);
    }

    /// Keep-alive timers armed now, by vJoy number.
    pub fn keep_alive_armed(&self) -> Vec<u32> {
        lock(&self.state)
            .keep_alive
            .iter()
            .filter(|(_, (_, t))| t.is_alive())
            .map(|(id, _)| *id)
            .collect()
    }
}

/// A vJoy that failed to open is tried again at most this often (`output._VJOY_RETRY`).
pub(super) const VJOY_RETRY: Duration = Duration::from_secs(3);

/// The output's name in the OUTPUT line (`trace.output`): "axis X", "axis Slider 1",
/// "Button 3", "Hat 1"; an axis the program has no name for reads "axis Axis 9".
pub(super) fn output_trace_name(kind: trace::Kind, index: u32) -> String {
    if kind != trace::Kind::Axis {
        return trace::output_name(kind, index);
    }
    let long = match index {
        1 => "X Axis".to_owned(),
        2 => "Y Axis".to_owned(),
        3 => "Z Axis".to_owned(),
        4 => "X Rotation".to_owned(),
        5 => "Y Rotation".to_owned(),
        6 => "Z Rotation".to_owned(),
        7 => "Slider 1".to_owned(),
        8 => "Slider 2".to_owned(),
        n => format!("Axis {n}"),
    };
    let short = long.strip_suffix(" Axis").unwrap_or(&long);
    format!("axis {}", short.trim())
}

impl VJoyWriter for OutputModule {
    fn write_vjoy(&mut self, vjoy_id: u32, write: VJoyWrite) -> bool {
        self.write_vjoy_outcome(vjoy_id, write) == WriteOutcome::Written
    }

    fn hold_vjoy_button(&mut self, vjoy_id: u32, button: u32, source: u64, pressed: bool) -> bool {
        self.hold_button(vjoy_id, button, source, pressed)
    }

    fn hold_vjoy_value(
        &mut self,
        vjoy_id: u32,
        hold: VJoyHold,
        source: u64,
        pressed: bool,
    ) -> bool {
        self.hold_value(vjoy_id, hold, source, pressed)
    }

    fn forget_vjoy_holds(&mut self) {
        let mut state = lock(&self.state);
        state.holds.clear();
        state.values.clear();
    }
}

impl XboxWriter for OutputModule {
    fn write_xbox(&mut self, pad_id: u32, target: XboxTarget, value: XboxValue) -> bool {
        self.write_xbox_value(pad_id, target, value)
    }
}
