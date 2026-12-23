// SPDX-License-Identifier: GPL-3.0-only

//! The control API's window placement calls (13 S142; settings 12 a and 40 a): `window.move`,
//! `window.state` and `screens.list`. The rules are `gremlin_ui::window_plumbing::tools::place`
//! over a [`PlaceSeam`] (Qt's windows and screens, given by the program's wiring); this file is the
//! registration, the `confirm` rule outside test mode and the "... by API" log line. The two
//! writing calls run on Qt's main thread through the API's main runner; `screens.list` is a read.
//! `register_facts` adds the facts `screens` section (the same answer; 01 S238).

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use gremlin_ui::window_plumbing::tools::place::{self, PlaceSeam};
use serde_json::{json, Map, Value};

/// The time each placement call may take.
const PLACE_TIMEOUT: Duration = Duration::from_secs(10);

fn window_arg() -> Arg {
    Arg::new(ArgType::Str)
        .required()
        .help("the window's shown title, any case; only the program's own windows")
}

fn confirm_arg() -> Arg {
    Arg::new(ArgType::Bool)
        .help("true: needed outside test mode, because the call changes what is on the screen")
}

/// `confirm: true` was given.
fn confirmed(args: &Map<String, Value>) -> bool {
    args.get("confirm").and_then(Value::as_bool) == Some(true)
}

/// The refusal outside test mode without `confirm` (setting 12 a).
fn needs_confirm(name: &str) -> CallError {
    CallError::new(
        format!(
            "{name} changes what is on the screen, so outside test mode it needs confirm: true."
        ),
        Code::Refused,
    )
}

fn failed(e: gremlin_ui::window_plumbing::windows::CallError) -> CallError {
    CallError::new(e.text, Code::from_text(e.code))
}

/// One placement call through the shared rules; its "... by API" line logged. A writing call
/// outside test mode needs `confirm: true` first (nothing is read or moved before that).
fn tool(
    name: &'static str,
    writes: bool,
    test_mode: bool,
    program: Arc<str>,
    seam: Arc<dyn PlaceSeam>,
) -> Handler {
    Arc::new(move |args: &Map<String, Value>| {
        if writes && !test_mode && !confirmed(args) {
            return Err(needs_confirm(name));
        }
        let done = place::call(seam.as_ref(), name, &Value::Object(args.clone()), &program)
            .map_err(failed)?;
        if let Some(line) = done.log {
            ::log::warn!(target: "system", "{line} by API");
        }
        Ok(done.result)
    })
}

/// Registers the placement calls (in the normal program and in test mode). `program` is the
/// program's title (windows may be named by their title bar text).
pub(crate) fn register(api: &ControlApi, program: &str, test_mode: bool, seam: Arc<dyn PlaceSeam>) {
    let program: Arc<str> = Arc::from(program);
    api.register(
        "window.move",
        CallSpec::new(
            "Moves one of the program's windows {window, x, y | screen}: to a position, kept \
             inside a screen's area, or centred on a screen by its name (screens.list). Outside \
             test mode it needs confirm: true (13 S142).",
        )
        .main_thread()
        .timeout(PLACE_TIMEOUT)
        .arg("window", window_arg())
        .arg(
            "x",
            Arg::new(ArgType::Int).help("the left edge in desktop pixels (with y)"),
        )
        .arg(
            "y",
            Arg::new(ArgType::Int).help("the top edge in desktop pixels (with x)"),
        )
        .arg(
            "screen",
            Arg::new(ArgType::Str).help("a screen's name from screens.list (instead of x and y)"),
        )
        .arg("confirm", confirm_arg()),
        tool(
            "window.move",
            true,
            test_mode,
            Arc::clone(&program),
            Arc::clone(&seam),
        ),
    );
    api.register(
        "window.state",
        CallSpec::new(
            "Puts one of the program's windows in a state {window, state}: normal, minimized, \
             maximized or hidden (the main window can't be hidden; tray.set sends it to the \
             tray). Outside test mode it needs confirm: true (13 S142).",
        )
        .main_thread()
        .timeout(PLACE_TIMEOUT)
        .arg("window", window_arg())
        .arg(
            "state",
            Arg::new(ArgType::Str)
                .required()
                .choices(place::STATES.iter().map(|s| json!(s)).collect())
                .help("normal, minimized, maximized or hidden"),
        )
        .arg("confirm", confirm_arg()),
        tool(
            "window.state",
            true,
            test_mode,
            Arc::clone(&program),
            Arc::clone(&seam),
        ),
    );
    api.register(
        "screens.list",
        CallSpec::new(
            "Every screen {name, x, y, width, height, scale, refresh, primary, windows} with the \
             titles of the program's shown windows on it (13 S142).",
        )
        .main_thread()
        .reads()
        .timeout(PLACE_TIMEOUT),
        tool("screens.list", false, test_mode, program, seam),
    );
}

/// Registers the facts `screens` section over `seam`. Qt's screens are read on the main thread:
/// on it directly, otherwise through a bounded hop that gives an error when it times out.
/// Call before `env_wiring::wire` so the environment record has the section.
pub(crate) fn register_facts(seam: Arc<dyn PlaceSeam>) {
    use gremlin_core::notices::MainThread;
    let main = gremlin_ui::main_thread_qt::QtMainThread;
    gremlin_core::facts::global().register(
        "screens",
        Arc::new(move || {
            if main.is_main() {
                return Ok(place::screens_value(seam.as_ref()));
            }
            let (send, answer) = std::sync::mpsc::channel();
            let hop = Arc::clone(&seam);
            main.post(Box::new(move || {
                let _ = send.send(place::screens_value(hop.as_ref()));
            }));
            answer
                .recv_timeout(PLACE_TIMEOUT)
                .map_err(|_| "screens: Qt's main thread did not answer in time".to_owned())
        }),
    );
}

#[cfg(test)]
mod tests;
