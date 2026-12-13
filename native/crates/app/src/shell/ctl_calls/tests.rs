// SPDX-License-Identifier: GPL-3.0-only

//! The control API's option, trace, log, dialog and tray calls against Python's answers
//! (`test/golden_files/make_ctl_option_answers.py`) and its rules.

use std::path::PathBuf;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, PropertyType, Value as Setting};
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{MainThread, NoticeHub};
use gremlin_ui::backends::options_window::{
    ProcessList, RowOption, RustOptionsWindowBackend, Speech, StartupEntry,
};

use super::*;
use crate::runtime::main_jobs::MainJobs;

struct NoStartup;

impl StartupEntry for NoStartup {
    fn read(&self) -> Option<bool> {
        None
    }
    fn note(&self) -> Option<String> {
        None
    }
    fn write(&self, _on: bool) -> bool {
        true
    }
}

struct NoSpeech;

impl Speech for NoSpeech {
    fn voices(&self) -> Vec<String> {
        Vec::new()
    }
    fn update_voice(&self, _name: &str) {}
}

struct NoProcesses;

impl ProcessList for NoProcesses {
    fn processes(&self) -> Vec<String> {
        Vec::new()
    }
}

fn golden() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files/ctl_option_answers.json");
    serde_json::from_slice(&std::fs::read(path).expect("golden file")).expect("golden JSON")
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-app-ctl-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The control API over the golden settings, registered as the program's file does.
fn api(dir: &Path, backend: usize) -> (Arc<ControlApi>, Arc<Config>) {
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    ));
    for row in golden()["settings"].as_array().unwrap() {
        let key = row["key"].as_str().unwrap();
        let parts: Vec<&str> = key.split('/').collect();
        let kind = PropertyType::from_name(row["type"].as_str().unwrap()).unwrap();
        let value = match (&kind, &row["value"]) {
            (PropertyType::Bool, Value::Bool(b)) => Setting::Bool(*b),
            (PropertyType::Int, v) => Setting::Int(v.as_i64().unwrap()),
            (PropertyType::Float, v) => Setting::Float(v.as_f64().unwrap()),
            (PropertyType::Dict, v) => Setting::Json(v.clone()),
            (_, v) => Setting::Text(v.as_str().unwrap().to_owned()),
        };
        config
            .register(
                parts[0],
                parts[1],
                parts[2],
                kind,
                value,
                row["description"].as_str().unwrap(),
                row["properties"].as_object().unwrap().clone(),
                true,
            )
            .unwrap();
    }
    let main = Arc::new(MainJobs::default());
    let notices: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let owner = Arc::clone(&config) as Arc<dyn ConfigOwner>;
    let window: Arc<dyn OptionsBackend> = Arc::new(RustOptionsWindowBackend::new(
        Arc::clone(&owner),
        // A custom row shares the key of a stored setting (as Options' scaling check does):
        // the call still answers the stored value, not the row's QML file.
        vec![RowOption {
            key: (
                "global".into(),
                "general".into(),
                "refresh-axis-on-activation".into(),
            ),
            description: String::new(),
            qml_path: "file:///qml:Row.qml".into(),
        }],
        notices,
        Arc::new(NoStartup),
        Arc::new(NoSpeech),
        Arc::new(NoProcesses),
    ));
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(
        &api,
        Parts {
            config: owner,
            history: None,
            logs_dir: Some(dir.to_path_buf()),
            backend,
            test_mode: true,
            options: Some(window),
        },
    );
    (api, config)
}

/// The golden answer as this API's answer shape: `{"ok": true, "result"}` or the error.
fn same_shape(answer: &Value) -> Value {
    match answer.get("error") {
        Some(error) => json!({"ok": false, "error": error, "code": answer["code"]}),
        None => json!({"ok": true, "result": answer["ok"]}),
    }
}

fn without_value(mut item: Value) -> Value {
    if let Some(map) = item.as_object_mut() {
        map.remove("value");
    }
    item
}

#[test]
fn the_option_calls_answer_as_python_does() {
    let dir = temp_dir("options");
    let golden = golden();
    for case in golden["cases"].as_array().unwrap() {
        let name = case["call"].as_str().unwrap();
        if name.starts_with("trace.") {
            continue;
        }
        // A fresh program for each case: a set one changes what the next reads.
        let (api, config) = api(&dir, 0);
        let got = api.dispatch(name, Some(&case["args"]));
        let want = same_shape(&case["answer"]);
        let changed = &case["answer"]["changed"];
        if changed.is_array() {
            // Python's fake settings never changed: its answer shows the old value. The Rust
            // answer shows the new one, which is what the setting was changed to.
            assert_eq!(
                without_value(got["result"].clone()),
                without_value(want["result"].clone()),
                "{case}"
            );
            assert_eq!(got["result"]["value"], changed[0][1], "{case}");
            let key = case["args"]["key"].as_str().unwrap();
            let p: Vec<&str> = key.split('/').collect();
            let stored = config.value(p[0], p[1], p[2]).unwrap();
            assert!(
                !matches!(&stored, Setting::Text(t) if t.is_empty()),
                "{key}: {stored:?}"
            );
        } else {
            assert_eq!(got, want, "{case}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_choice_set_in_the_shown_words_is_stored_as_stored() {
    let dir = temp_dir("choice");
    let (api, config) = api(&dir, 0);
    let key = json!({"key": "global/general/device-change-behavior", "value": "Ignore"});
    assert_eq!(api.dispatch("option.set", Some(&key))["ok"], json!(true));
    assert_eq!(
        config
            .value("global", "general", "device-change-behavior")
            .unwrap(),
        Setting::Text("Ignore".into())
    );
    let key = json!({"key": "global/general/device-change-behavior", "value": "Stop"});
    assert_eq!(api.dispatch("option.set", Some(&key))["ok"], json!(true));
    assert_eq!(
        config
            .value("global", "general", "device-change-behavior")
            .unwrap(),
        Setting::Text("Disable".into()),
        "Options says Stop for the stored Disable"
    );
    // The switch is the user's.
    let switch = json!({"key": "global/control/allow-other-programs", "value": false});
    let answer = api.dispatch("option.set", Some(&switch));
    assert_eq!(answer["code"], json!("refused"));
    assert_eq!(answer["error"], golden()["switch_refused"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_option_change_is_titled_as_history_shows_it() {
    assert_eq!(history_title("ui/general/ui-scale"), "Changed UI scale");
}

#[test]
fn trace_categories_and_their_errors_are_pythons() {
    let dir = temp_dir("trace");
    let golden = golden();
    let (api, _) = api(&dir, 0);
    let status = api.dispatch("trace.status", None);
    let names: Vec<String> = status["result"]["categories"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let mut want: Vec<String> = golden["trace_categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let mut have = names.clone();
    have.sort();
    want.sort();
    assert_eq!(have, want);
    assert!(status["result"]["tracing"].is_boolean());
    assert!(status["result"]["file"].is_string());
    for case in golden["cases"].as_array().unwrap() {
        let name = case["call"].as_str().unwrap();
        if name.starts_with("trace.") {
            assert_eq!(
                api.dispatch(name, Some(&case["args"])),
                same_shape(&case["answer"]),
                "{case}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_log_call_gives_the_last_lines_and_checks_its_arguments() {
    let dir = temp_dir("log");
    let (api, _) = api(&dir, 0);
    let text: String = (1..=5000).map(|n| format!("line {n}\n")).collect();
    std::fs::write(dir.join("system.log"), text).unwrap();
    std::fs::write(dir.join("trace.log"), "a\nb\n").unwrap();
    let got = api.dispatch("log", Some(&json!({"lines": 3})));
    assert_eq!(
        got["result"]["lines"],
        json!(["line 4998", "line 4999", "line 5000"])
    );
    assert_eq!(
        got["result"]["file"],
        json!(dir.join("system.log").display().to_string())
    );
    let got = api.dispatch("log", Some(&json!({"which": "trace"})));
    assert_eq!(got["result"]["lines"], json!(["a", "b"]));
    let got = api.dispatch("log", None);
    assert_eq!(got["result"]["lines"].as_array().unwrap().len(), 50);
    for bad in [
        json!({"lines": 0}),
        json!({"lines": 2001}),
        json!({"which": "x"}),
    ] {
        assert_eq!(api.dispatch("log", Some(&bad))["code"], json!("bad_args"));
    }
    std::fs::remove_file(dir.join("trace.log")).unwrap();
    let none = api.dispatch("log", Some(&json!({"which": "trace"})));
    assert_eq!(none["result"]["lines"], json!([]));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_window_calls_wait_for_the_window() {
    let dir = temp_dir("window");
    let (api, _) = api(&dir, 0);
    for (name, args) in [
        ("commands", json!({})),
        ("command.run", json!({"id": "file.load"})),
        ("profile.save", json!({})),
    ] {
        let got = api.dispatch(name, Some(&args));
        assert_eq!(got["code"], json!("not_ready"), "{name}");
        assert_eq!(got["error"], json!("The program's window isn't ready yet."));
    }
    // command.run's id is checked before it runs.
    assert_eq!(
        api.dispatch("command.run", Some(&json!({})))["code"],
        json!("bad_args")
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_test_dialog_answer_is_queued_and_checked_as_python_does() {
    let dir = temp_dir("dialog");
    let (api, _) = api(&dir, 0);
    let bad = |args: Value, text: &str| {
        let got = api.dispatch("test.answer_dialog", Some(&args));
        assert_eq!(got["code"], json!("bad_args"), "{args}");
        assert_eq!(got["error"], json!(text), "{args}");
    };
    bad(json!({}), "test.answer_dialog takes path or cancel: true.");
    bad(
        json!({"path": "C:/x/y.json", "cancel": true}),
        "test.answer_dialog takes path or cancel: true.",
    );
    bad(json!({"path": "relative.json"}), "Give the full path.");
    let file = std::env::temp_dir()
        .join("answer.json")
        .display()
        .to_string();
    let got = api.dispatch("test.answer_dialog", Some(&json!({"path": file})));
    assert_eq!(got["result"], json!({"answer": file}));
    let got = api.dispatch("test.answer_dialog", Some(&json!({"cancel": true})));
    assert_eq!(got["result"], json!({"answer": "cancel"}));
    let queue = gremlin_ui_shim::window_tools_ffi::next_dialog_answer;
    assert_eq!(queue("file"), Some(file));
    assert_eq!(queue("file"), None, "the cancel");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_tray_reads_as_python_answers_with_no_tray() {
    let dir = temp_dir("tray");
    let (api, _) = api(&dir, 0);
    assert_eq!(
        api.dispatch("test.read_tray", None)["result"],
        json!({"shown": false, "trayed": false, "tooltip": "", "menu": []})
    );
    let _ = std::fs::remove_dir_all(dir);
}
