// SPDX-License-Identifier: GPL-3.0-only

//! `AppOscHost` as the actions' OSC runtime (`OscRuntime`) and the Condition's missing-input line.

use super::AppOscHost;
use gremlin_core::event::InputType;
use gremlin_core::sync::lock;
use gremlin_core::trace::{OscArea, OscOpts};

impl AppOscHost {
    /// The bounded log line for a Condition's missing OSC input (`trace.log_limited`): 10
    /// per input per Run, then one with the note, then none until Run start.
    pub(super) fn condition_missing_line(&self, uid: &str) -> Option<String> {
        let text =
            format!("Condition: OSC input {uid} is missing; the condition runs neither branch.");
        self.tracer
            .log_limited("system", &format!("condition-osc {uid}"), &text)
    }
}

/// What actions reach of OSC (`osc_persist.osc_rows()`, `OscRuntime().play`): the macro OSC
/// step and a Condition on an OSC input (09 S159).
impl gremlin_core::output::OscRuntime for AppOscHost {
    fn identifier_of_uid(&self, uid: &str) -> Option<(InputType, u32)> {
        let inner = lock(&self.inner);
        inner.rows.by_uid(uid).map(|r| (r.input_type, r.id))
    }

    fn uid_of_number(&self, input_type: InputType, id: u32) -> Option<String> {
        let inner = lock(&self.inner);
        inner.rows.by_number(input_type, id).map(|r| r.uid.clone())
    }

    /// `OscAction.__call__` (gremlin/macro.py:1010).
    fn play_step(&self, uid: Option<&str>, value: f64) -> bool {
        let row = uid.and_then(|u| lock(&self.inner).rows.by_uid(u).cloned());
        let Some(row) = row else {
            // No input chosen, or one OSC doesn't have (D-09-OSC-TRACE).
            let shown = uid.unwrap_or("(none chosen)");
            self.trace(
                || format!("macro OSC step: input {shown} is missing (not played)"),
                false,
                true,
                &format!("macro {}", uid.unwrap_or("None")),
            );
            return false;
        };
        if row.input_type == InputType::JoystickAxis {
            self.play(&row.uid, "axis", value.clamp(-1.0, 1.0))
        } else {
            self.play(&row.uid, "button", value)
        }
    }

    /// `JoystickCondition.State.get` for a missing OSC input: a bounded log line (10 per
    /// input per Run, cleared at Run start, `trace.log_limited`) and a trace line.
    fn condition_missing(&self, uid: Option<&str>) {
        let uid = uid.unwrap_or("None");
        if let Some(line) = self.condition_missing_line(uid) {
            log::warn!(target: "system", "{line}");
        }
        if self.tracer.osc_on(OscArea::Inputs) {
            self.tracer.osc(
                OscArea::Inputs,
                &format!("condition: OSC input {uid} is missing (no branch runs)"),
                OscOpts {
                    blocked: true,
                    warning: true,
                    key: Some(&format!("condition {uid}")),
                    ..OscOpts::default()
                },
            );
        }
    }
}
