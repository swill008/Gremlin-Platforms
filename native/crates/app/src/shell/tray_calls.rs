// SPDX-License-Identifier: GPL-3.0-only

//! The control API's tray calls (13 S153; settings 12 a and 40 a): `tray.set {state: in|out}` hides
//! the main window to the tray or shows it again, the same way the tray menu's Show/Hide entry
//! does; `tray.state` answers {shown, trayed, tooltip} in every mode (test mode keeps
//! `test.read_tray`, S46). The tray is reached through [`TrayControl`] (the program's is
//! `tray_host::QtTrayControl`; tests give a fake). `tray.set` is a waiting call: the request is one
//! hop to Qt's thread, then the call waits a bounded time for the window to settle, so its answer
//! is the state the window is really in.

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use serde_json::{json, Map, Value};

use crate::tray_host::{TrayBusy, TrayControl};

/// The call's limit (the hop at most 5 s, then the settle).
const SET_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the window may take to settle after the request.
const SETTLE: Duration = Duration::from_secs(3);
/// The gap between looks while it settles.
const POLL: Duration = Duration::from_millis(20);

/// Why `tray.set in` is refused with no tray icon shown (setting 40 a).
pub(crate) const NO_ICON_REFUSAL: &str = "No tray icon is shown, so a window hidden to the tray \
would have no way back; tray.set in is refused.";

/// The tray's lock stayed held (a stuck tray call): every tray read answers this, not a hang.
fn busy(_: TrayBusy) -> CallError {
    CallError::new("The tray is busy; try again.", Code::Busy)
}

/// `confirm: true` was given.
fn confirmed(args: &Map<String, Value>) -> bool {
    args.get("confirm").and_then(Value::as_bool) == Some(true)
}

/// `tray.set`: the window goes to the tray or comes back, then the call waits for it.
fn set(
    control: &dyn TrayControl,
    test_mode: bool,
    settle: Duration,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let in_tray = match args.get("state").and_then(Value::as_str) {
        Some("in") => true,
        Some("out") => false,
        _ => {
            return Err(CallError::new(
                "tray.set needs state: in or out.",
                Code::BadArgs,
            ))
        }
    };
    if !test_mode && !confirmed(args) {
        return Err(CallError::new(
            "tray.set changes what is on the screen, so outside test mode it needs confirm: true.",
            Code::Refused,
        ));
    }
    if in_tray && !control.shown().map_err(busy)? {
        return Err(CallError::new(NO_ICON_REFUSAL, Code::Refused));
    }
    if control.trayed().map_err(busy)? != in_tray {
        if !control.request(in_tray) {
            return Err(CallError::new(
                "The program's window thread did not take the request in time.",
                Code::Timeout,
            ));
        }
        let clock = SystemClock;
        let began = clock.monotonic();
        // A busy read is "not settled yet": the request is already with Qt's thread, so the
        // poll goes on until the limit, then answers the limit's own failure.
        while control.trayed().ok() != Some(in_tray) {
            if clock.monotonic().saturating_sub(began) >= settle {
                return Err(CallError::new(
                    format!(
                        "The window did not {} within {} s.",
                        if in_tray {
                            "go to the tray"
                        } else {
                            "come back from the tray"
                        },
                        settle.as_secs_f64()
                    ),
                    Code::Failed,
                ));
            }
            clock.sleep(POLL);
        }
        ::log::warn!(
            target: "system",
            "{} by API",
            if in_tray {
                "Hid the main window to the tray"
            } else {
                "Showed the main window from the tray"
            }
        );
    }
    Ok(json!({"trayed": control.trayed().map_err(busy)?}))
}

/// `tray.state`.
fn state(control: &dyn TrayControl) -> Result<Value, CallError> {
    Ok(json!({
        "shown": control.shown().map_err(busy)?,
        "trayed": control.trayed().map_err(busy)?,
        "tooltip": control.tooltip().map_err(busy)?,
    }))
}

/// Registers the tray calls (in the normal program and in test mode).
pub(crate) fn register(api: &ControlApi, test_mode: bool, control: Arc<dyn TrayControl>) {
    register_with(api, test_mode, control, SETTLE);
}

fn register_with(
    api: &ControlApi,
    test_mode: bool,
    control: Arc<dyn TrayControl>,
    settle: Duration,
) {
    let setter = Arc::clone(&control);
    let set_handler: Handler =
        Arc::new(move |args: &Map<String, Value>| set(setter.as_ref(), test_mode, settle, args));
    api.register(
        "tray.set",
        CallSpec::new(
            "Hides the main window to the tray, or shows it again, as the tray menu's Show/Hide \
             entry does {state: in|out}; in is refused when no tray icon is shown. Outside test \
             mode it needs confirm: true (13 S153).",
        )
        .waits()
        .timeout(SET_TIMEOUT)
        .arg(
            "state",
            Arg::new(ArgType::Str)
                .required()
                .choices(vec![json!("in"), json!("out")])
                .help("in: hide the main window to the tray; out: show it again"),
        )
        .arg(
            "confirm",
            Arg::new(ArgType::Bool).help(
                "true: needed outside test mode, because the call changes what is on the screen",
            ),
        ),
        set_handler,
    );
    api.register(
        "tray.state",
        CallSpec::new("The tray: {shown, trayed, tooltip} (13 S153).").reads(),
        Arc::new(move |_| state(control.as_ref())),
    );
}

#[cfg(test)]
mod tests;
