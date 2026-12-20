// SPDX-License-Identifier: GPL-3.0-only

//! The control API's one action list (13 S118-S123, D-13-ACTION-LIST): `action.list` and
//! `action.run`. Every window declares its buttons', menu items' and links' actions in its own
//! QML code (`theme/Gremlin/Menus/commands.js`); these calls reach that list through the main
//! window's `Backend` rules (`api_action_list` / `api_action_run` over `qml/action_bridge.js`),
//! as `command.run` reaches the menu commands. `action.run` keeps `command.run`'s refusals:
//! both look in [`ctl_calls::is_refused_command`].

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use serde_json::{json, Map, Value};

use super::ctl_calls;

/// What the calls ask of the program: one `Backend` call by name (main thread).
pub(crate) trait ActionBackend: Send + Sync {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError>;
}

/// The main window's `Backend` by its address (0: not up yet, the calls answer not ready).
struct RealBackend(usize);

impl ActionBackend for RealBackend {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        ctl_calls::backend_call_at(self.0, name, args)
    }
}

/// Registers `action.list` and `action.run` over the main window's `Backend` at `backend`.
pub(crate) fn register(api: &ControlApi, backend: usize, test_mode: bool) {
    register_over(api, Arc::new(RealBackend(backend)), test_mode);
}

fn window_arg() -> Arg {
    Arg::new(ArgType::Str)
        .required()
        .help("the window's shown title, any case")
}

/// The calls over any backend (tests give a fake).
pub(crate) fn register_over(api: &ControlApi, backend: Arc<dyn ActionBackend>, test_mode: bool) {
    let list_backend = Arc::clone(&backend);
    let list: Handler = Arc::new(move |args| action_list(&*list_backend, args));
    api.register(
        "action.list",
        CallSpec::new(
            "A window's actions (buttons, menu items, links): id, text, args, enabled and why \
             not; a closed window is opened first.",
        )
        .main_thread()
        .reads()
        .arg("window", window_arg())
        .arg(
            "page",
            Arg::new(ArgType::Str)
                .help("a main window page to show first: home, bindings, logical, keyboard, osc, outputView, xboxView"),
        ),
        list,
    );
    let run: Handler = Arc::new(move |args| action_run(&*backend, args, test_mode));
    api.register(
        "action.run",
        CallSpec::new("Runs one of a window's actions by its id {window, action}, with no click.")
            .main_thread()
            .arg("window", window_arg())
            .arg(
                "action",
                Arg::new(ArgType::Str)
                    .required()
                    .help("the action's id, from action.list"),
            )
            .arg(
                "args",
                Arg::new(ArgType::Object)
                    .help("the action's arguments as action.list declares them, e.g. {\"row\": \"Button 5\"}"),
            )
            .arg(
                "confirm",
                Arg::new(ArgType::Bool).help(
                    "answer the question a destructive action asks Yes in the same step (logged)",
                ),
            )
            .wait_flag(),
        run,
    );
}

fn action_list(backend: &dyn ActionBackend, args: &Map<String, Value>) -> Result<Value, CallError> {
    backend.call("action_list", &json!([Value::Object(args.clone())]))
}

/// The request the QML side gets: only the arguments it reads (`wait` is the API's own).
fn run_request(args: &Map<String, Value>) -> Value {
    let mut out = Map::new();
    for key in ["window", "action", "args", "confirm"] {
        if let Some(v) = args.get(key) {
            out.insert(key.to_owned(), v.clone());
        }
    }
    Value::Object(out)
}

fn action_run(
    backend: &dyn ActionBackend,
    args: &Map<String, Value>,
    test_mode: bool,
) -> Result<Value, CallError> {
    let window = args
        .get("window")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let id = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !test_mode {
        // 13 S104, S118: the same refusal list as command.run, by the action's id or its text.
        let text = backend
            .call("action_list", &json!([{ "window": window }]))
            .ok()
            .and_then(|list| {
                list["actions"]
                    .as_array()?
                    .iter()
                    .find(|row| row["id"].as_str() == Some(id))
                    .and_then(|row| row["text"].as_str().map(str::to_owned))
            })
            .unwrap_or_default();
        if ctl_calls::is_refused_command(id) || ctl_calls::is_refused_command(&text) {
            return Err(CallError::new(
                ctl_calls::DISPLAYS_OFF_REFUSED,
                Code::Refused,
            ));
        }
    }
    let answer = backend.call("action_run", &json!([run_request(args)]))?;
    if let Some(title) = answer.get("answered").and_then(Value::as_str) {
        // S123: the question answered for the caller is logged.
        ::log::warn!(
            target: "system",
            "API: action.run {window} {id} confirm: true, answered Yes: {title}"
        );
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use gremlin_core::clock::SystemClock;

    use super::*;

    /// A main window whose action list answers `list` and whose runs answer `run`; the calls
    /// it was given, in order.
    struct Fake {
        list: Value,
        run: Result<Value, CallError>,
        called: Mutex<Vec<(String, Value)>>,
    }

    impl ActionBackend for Fake {
        fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
            self.called
                .lock()
                .unwrap()
                .push((name.to_owned(), args.clone()));
            if name == "action_list" {
                Ok(self.list.clone())
            } else {
                self.run.clone()
            }
        }
    }

    fn fake(run: Result<Value, CallError>) -> Arc<Fake> {
        Arc::new(Fake {
            list: json!({"window": "Gremlin", "key": "main", "actions": [
                {"id": "tools.displaysOff", "text": "Turn displays off now", "window": "main",
                 "args": [], "enabled": true, "destructive": false, "undoable": false},
                {"id": "library.delete", "text": "Delete", "window": "library",
                 "args": [{"name": "row", "type": "string", "required": true, "about": ""}],
                 "enabled": false, "reason": "Select a device first.",
                 "destructive": true, "undoable": true}]}),
            run,
            called: Mutex::new(Vec::new()),
        })
    }

    fn api_over(fake: &Arc<Fake>, test_mode: bool) -> Arc<ControlApi> {
        let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
        register_over(&api, Arc::clone(fake) as Arc<dyn ActionBackend>, test_mode);
        api
    }

    fn ok(api: &ControlApi, call: &str, args: Value) -> Value {
        let a = api.dispatch(call, Some(&args));
        assert_eq!(a["ok"], true, "{call}: {a}");
        a["result"].clone()
    }

    fn err(api: &ControlApi, call: &str, args: Value) -> String {
        let a = api.dispatch(call, Some(&args));
        assert_eq!(a["ok"], false, "{call} should fail: {a}");
        a["code"].as_str().unwrap_or_default().to_owned()
    }

    /// Fails on the old code: neither call was registered (`unknown_call`).
    #[test]
    fn action_list_answers_the_windows_records() {
        let fake = fake(Ok(json!({"ran": true})));
        let api = api_over(&fake, true);
        let list = ok(&api, "action.list", json!({"window": "Gremlin"}));
        assert_eq!(list["actions"][1]["id"], "library.delete");
        assert_eq!(list["actions"][1]["reason"], "Select a device first.");
        assert_eq!(fake.called.lock().unwrap()[0].0, "action_list");
    }

    /// Declared arguments (S26, S122): window is required, args must be an object, confirm a
    /// bool; nothing reaches the window. Fails on the old code: `unknown_call`, not bad_args.
    #[test]
    fn action_run_refuses_wrong_arguments_before_the_window() {
        let fake = fake(Ok(json!({"ran": true})));
        let api = api_over(&fake, true);
        for bad in [
            json!({"action": "library.delete"}),
            json!({"window": "Gremlin"}),
            json!({"window": "Gremlin", "action": "library.delete", "args": "row"}),
            json!({"window": "Gremlin", "action": "library.delete", "confirm": "yes"}),
            json!({"window": "Gremlin", "action": "library.delete", "nope": 1}),
        ] {
            assert_eq!(err(&api, "action.run", bad.clone()), "bad_args", "{bad}");
        }
        assert!(fake.called.lock().unwrap().is_empty());
    }

    /// An unknown id and a disabled action come back as the window answers them (not_found;
    /// ran false with the reason). Fails on the old code: `unknown_call`.
    #[test]
    fn action_run_passes_unknown_and_disabled_answers_through() {
        let fake = fake(Err(CallError::new(
            "No action called 'library.nope' in Device Library.",
            Code::NotFound,
        )));
        let api = api_over(&fake, true);
        let code = err(
            &api,
            "action.run",
            json!({"window": "Device Library", "action": "library.nope"}),
        );
        assert_eq!(code, "not_found");

        let fake = super::tests::fake(Ok(
            json!({"ran": false, "reason": "Select a device first."}),
        ));
        let api = api_over(&fake, true);
        let got = ok(
            &api,
            "action.run",
            json!({"window": "Device Library", "action": "library.delete", "args": {"row": "x"}}),
        );
        assert_eq!(
            got,
            json!({"ran": false, "reason": "Select a device first."})
        );
    }

    /// confirm: true reaches the window with the args, `wait` does not; the answered question
    /// comes back (S123). Fails on the old code: `unknown_call`.
    #[test]
    fn action_run_hands_confirm_and_args_to_the_window() {
        let fake = fake(Ok(json!({"ran": true, "answered": "Delete EVO R?"})));
        let api = api_over(&fake, true);
        let got = ok(
            &api,
            "action.run",
            json!({"window": "Device Library", "action": "library.delete",
                   "args": {"row": "EVO R"}, "confirm": true}),
        );
        assert_eq!(got["answered"], "Delete EVO R?");
        let called = fake.called.lock().unwrap();
        let (name, sent) = called.last().unwrap();
        assert_eq!(name, "action_run");
        assert_eq!(
            sent,
            &json!([{"window": "Device Library", "action": "library.delete",
                     "args": {"row": "EVO R"}, "confirm": true}])
        );
    }

    /// S104, S118: the displays-off action is refused outside test mode, by id or by its
    /// shown text, from the one list command.run uses; in test mode it runs. Fails on the old
    /// code: `unknown_call` (and the refusal list was private to command.run).
    #[test]
    fn action_run_keeps_the_displays_off_refusal() {
        let fake = fake(Ok(json!({"ran": true})));
        let api = api_over(&fake, false);
        assert_eq!(
            err(
                &api,
                "action.run",
                json!({"window": "Gremlin", "action": "tools.displaysOff"})
            ),
            "refused"
        );
        assert!(!fake
            .called
            .lock()
            .unwrap()
            .iter()
            .any(|(n, _)| n == "action_run"));
        // Outside test mode other actions still run.
        ok(
            &api,
            "action.run",
            json!({"window": "Gremlin", "action": "library.delete", "args": {"row": "x"}}),
        );
        let api = api_over(&fake, true);
        ok(
            &api,
            "action.run",
            json!({"window": "Gremlin", "action": "tools.displaysOff"}),
        );
        assert!(ctl_calls::is_refused_command("tray.displaysOffNow"));
        assert!(!ctl_calls::is_refused_command("library.delete"));
    }
}
