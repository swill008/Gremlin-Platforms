// SPDX-License-Identifier: GPL-3.0-only

//! Records the results of Reset Devices (D-02-RESET-DEVICES): one system.log line per device,
//! a HIDHIDE trace line per device when the Trace tab's HidHide row is ticked, and a fresh
//! expected.json for a running Input Tester. Never touches a device and never counts as a
//! HidHide change. Python `gremlin/device_reset_log.py`.
//!
//! What the log needs from the program (the system log, the trace, the Input Tester link)
//! comes through [`ReportEnv`], so tests record the lines.

use std::collections::HashMap;

use super::{ResetDevice, ResetResult, BACK_TIMEOUT};

pub const OK: &str = "ok";
pub const BACK: &str = "back ✓ (plugged back in)";

/// A result as the log reads it: any object with the fields Python reads by `getattr`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoggedResult {
    pub usb_id: String,
    pub name: Option<String>,
    pub outcome: String,
    pub code: Option<i64>,
    pub back_after: Option<f64>,
    /// `result.text` when it is a non-empty string.
    pub text: Option<String>,
}

impl From<&ResetResult> for LoggedResult {
    fn from(result: &ResetResult) -> Self {
        Self {
            usb_id: result.usb_id.clone(),
            name: None,
            outcome: result.outcome.as_str().to_owned(),
            code: result.code,
            back_after: result.back_after,
            text: Some(result.text()),
        }
    }
}

/// What the report writes to and asks.
pub trait ReportEnv {
    /// A system.log line (INFO).
    fn info(&self, text: &str);
    /// A system.log line (WARNING).
    fn warning(&self, text: &str);
    /// `trace.enabled() and trace.hidhide_ticked()`.
    fn tracing(&self) -> bool;
    /// `trace.hidhide(text, warning=warning)`.
    fn trace_hidhide(&self, text: &str, warning: bool);
    /// `input_tester_link.running() or input_tester_link.expected_file().exists()`; an error is
    /// what Python's exception was.
    fn tester_wants_expected(&self) -> Result<bool, String>;
    /// `input_tester_link.write_expected()`.
    fn write_expected(&self) -> Result<(), String>;
}

/// The result as the window shows it, e.g. "reset ✓ · back after 2.4 s".
pub fn outcome_text(result: &LoggedResult) -> String {
    if let Some(text) = result.text.as_deref().filter(|t| !t.is_empty()) {
        return text.to_owned();
    }
    match result.outcome.as_str() {
        OK => match result.back_after {
            None => format!("reset ✓ · not back after {BACK_TIMEOUT:.0} s"),
            Some(back) => format!("reset ✓ · back after {back:.1} s"),
        },
        "restart" => "needs a Windows restart, or unplug it and plug it back in".to_owned(),
        "not_found" => "not found".to_owned(),
        "declined" => "permission declined".to_owned(),
        "failed" | "" => match result.code {
            Some(code) => format!("failed: {code}"),
            None => "failed: None".to_owned(),
        },
        other => other.to_owned(),
    }
}

fn names(devices: &[ResetDevice]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for dev in devices {
        let name = if dev.name.is_empty() {
            &dev.windows_name
        } else {
            &dev.name
        };
        if !dev.usb_id.is_empty() && !name.is_empty() {
            out.insert(dev.usb_id.clone(), name.clone());
        }
    }
    out
}

/// Logs, traces and tells the tester about a finished reset. `devices` (the window's rows)
/// only supplies names.
pub fn report(results: &[LoggedResult], devices: &[ResetDevice], env: &dyn ReportEnv) {
    let names = names(devices);
    let tracing = env.tracing();
    for result in results {
        let usb_id = &result.usb_id;
        let name = result
            .name
            .clone()
            .filter(|n| !n.is_empty())
            .or_else(|| names.get(usb_id).cloned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| usb_id.clone());
        let text = format!(
            "Reset Devices: {name} ({usb_id}) → {}",
            outcome_text(result)
        );
        env.info(&text);
        if tracing {
            env.trace_hidhide(&text, result.outcome != OK);
        }
    }
    if results.is_empty() {
        return;
    }
    let done =
        env.tester_wants_expected()
            .and_then(|wanted| if wanted { env.write_expected() } else { Ok(()) });
    if done.is_err() {
        env.warning("Reset Devices: expected.json not updated");
    }
}

/// One system.log line when a device whose reset left it not back (or needing a restart) is
/// plugged back in while the window is open (02 S144 RW3).
pub fn report_back(device: &ResetDevice, env: &dyn ReportEnv) {
    let usb_id = &device.usb_id;
    let name = names(std::slice::from_ref(device))
        .get(usb_id)
        .cloned()
        .unwrap_or_else(|| usb_id.clone());
    env.info(&format!("Reset Devices: {name} ({usb_id}) → {BACK}"));
}
