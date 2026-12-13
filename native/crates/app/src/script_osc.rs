// SPDX-License-Identifier: GPL-3.0-only

//! What a user script reaches of OSC: its output (`osc.send("target", "/address", 1.0)`, Python
//! `gremlin.user_script.ScriptOsc`) and OSC's inputs (an `OscInputVariable` resolving its
//! `uid`, Python `OscDevice().rows.by_uid`).
//!
//! The output sends to a target by name only, through the program's OSC sender (the one the
//! Send OSC action uses: the output switch, the Run check, the Monitor and the real or
//! recording socket are the sender's), so a script never opens a socket of its own and a
//! send goes out only where the sender allows it (test mode records, a real send refuses
//! unless the real program enabled real mode). A problem is a blocked Inputs line in Trace
//! and a warning in the user log, once per address or target name for the Run.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use gremlin_core::event::InputType;
use gremlin_core::osc;
use gremlin_core::output::{OscArg as CoreArg, OscRequest, OscSender, OscType, OscValue};
use gremlin_core::pytext::casefold;
use gremlin_core::sync::lock;
use gremlin_core::trace::{OscArea, OscOpts, Tracer};
use gremlin_scripting::{OscArg, OscInput, OscInputs, OscOutput};

use crate::osc_host::{AppOscHost, OscRows};

/// OSC's targets as `(id, name)` now (`osc_output._settings()` targets).
pub type Targets = Arc<dyn Fn() -> Vec<(String, String)> + Send + Sync>;

/// `ScriptOsc` over the program's OSC sender.
pub struct AppScriptOsc {
    targets: Targets,
    sender: Mutex<Box<dyn OscSender>>,
    tracer: Tracer,
    /// `log_once`'s keys: one set per Run (the object is made for a Run's scripts).
    logged: Mutex<HashSet<String>>,
}

impl AppScriptOsc {
    pub fn new(targets: Targets, sender: Box<dyn OscSender>, tracer: Tracer) -> Self {
        Self {
            targets,
            sender: Mutex::new(sender),
            tracer,
            logged: Mutex::new(HashSet::new()),
        }
    }

    /// `ScriptOsc._target_id`: the id of the target with this name (any case), or `None`.
    fn target_id(&self, name: &str) -> Option<String> {
        let wanted = casefold(name.trim());
        if wanted.is_empty() {
            return None;
        }
        (self.targets)()
            .into_iter()
            .find(|(_, target)| casefold(target.trim()) == wanted)
            .map(|(id, _)| id)
            .filter(|id| !id.is_empty())
    }

    /// A refused send: the blocked Inputs line, and the user log's warning the first time.
    fn refused(&self, trace_text: &str, trace_key: &str, once_key: &str, log_text: &str) {
        if self.tracer.osc_on(OscArea::Inputs) {
            self.tracer.osc(
                OscArea::Inputs,
                trace_text,
                OscOpts {
                    blocked: true,
                    key: Some(trace_key),
                    ..OscOpts::default()
                },
            );
        }
        if lock(&self.logged).insert(once_key.to_owned()) {
            log::warn!(target: "user", "{log_text} (shown once; it may keep happening)");
        }
    }
}

/// A script's value as the sender's value; the kind the script asked for decides how a
/// bool or a whole number is written when it is sent as text (`osc_output._text`).
fn core_arg(value: &OscArg, kind: OscType) -> CoreArg {
    let value = match (value, kind) {
        (OscArg::Text(text), _) => OscValue::Text(text.clone()),
        (OscArg::Bool(on), OscType::Text) => {
            OscValue::Text(if *on { "True" } else { "False" }.to_owned())
        }
        (OscArg::Bool(on), _) => OscValue::Number(f64::from(u8::from(*on))),
        (OscArg::Int(number), OscType::Text) => OscValue::Text(number.to_string()),
        #[allow(clippy::cast_precision_loss)]
        (OscArg::Int(number), _) => OscValue::Number(*number as f64),
        (OscArg::Float(number), _) => OscValue::Number(*number),
    };
    CoreArg { value, kind }
}

impl OscOutput for AppScriptOsc {
    /// `ScriptOsc.send`: the address check, the target by name, then the sender.
    fn send(
        &self,
        target_name: &str,
        address: &str,
        values: &[OscArg],
        types: Option<&[String]>,
    ) -> bool {
        let reason = osc::check(address, false);
        if !reason.is_empty() {
            self.refused(
                &format!("script send to {address} refused: {reason}"),
                &format!("script-address {address}"),
                &format!("script-osc-address {address}"),
                &format!("Script OSC send to '{address}' refused: {reason}"),
            );
            return false;
        }
        let Some(target) = self.target_id(target_name) else {
            self.refused(
                &format!("script send to {address} refused: no target named {target_name}"),
                &format!("script-target {target_name}"),
                &format!("script-osc-target {target_name}"),
                &format!("Script OSC send refused: no OSC target named '{target_name}'."),
            );
            return false;
        };
        let args = values
            .iter()
            .enumerate()
            .map(|(index, value)| {
                let kind = types
                    .and_then(|kinds| kinds.get(index))
                    .and_then(|name| OscType::from_name(name))
                    .unwrap_or(OscType::Auto);
                core_arg(value, kind)
            })
            .collect();
        lock(&self.sender).send(OscRequest {
            target,
            address: address.to_owned(),
            args,
            source: "script".to_owned(),
        })
    }
}

/// OSC's inputs for `OscInputVariable`, from the program's OSC host.
pub struct AppOscInputs(pub Arc<AppOscHost>);

/// The `InputType` member name a script sees.
fn member(input_type: InputType) -> &'static str {
    match input_type {
        InputType::JoystickAxis => "JoystickAxis",
        InputType::JoystickButton => "JoystickButton",
        InputType::JoystickHat => "JoystickHat",
        InputType::Keyboard => "Keyboard",
        InputType::Mouse => "Mouse",
        InputType::VirtualButton => "VirtualButton",
        InputType::Invalid => "Invalid",
    }
}

/// OSC's inputs as a script's `OscRow` shows them.
fn inputs_of(rows: &OscRows) -> Vec<OscInput> {
    rows.rows()
        .iter()
        .map(|row| OscInput {
            uid: row.uid.clone(),
            input_type: member(row.input_type).to_owned(),
            input_id: i64::from(row.id),
            label: row.label.clone(),
            mode: row.mode.clone(),
            cmd_mode: row.cmd_mode.clone(),
            data: row.data.clone(),
            source: i64::try_from(row.source).unwrap_or(0),
            range_min: row.range_min,
            range_max: row.range_max,
            trigger: row.trigger,
            delay_ms: row.delay_ms,
            enc_format: row.enc_format.clone(),
            enc_step: row.enc_step,
            enc_output: row.enc_output.clone(),
            invert: row.invert,
            deadzone: row.deadzone,
            enc_accel: row.enc_accel.clone(),
        })
        .collect()
}

impl OscInputs for AppOscInputs {
    fn rows(&self) -> Vec<OscInput> {
        inputs_of(&self.0.rows())
    }
}

#[cfg(test)]
mod tests;
