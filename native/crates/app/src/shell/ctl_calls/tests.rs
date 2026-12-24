// SPDX-License-Identifier: GPL-3.0-only

//! The control API's option, trace, log, dialog and tray calls against the saved answers
//! of the earlier program (kept by hand) and its rules.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, PropertyType, Value as Setting};
use gremlin_core::device_pack::LiveDevice;
use gremlin_core::error::GremlinError;
use gremlin_core::modules::{ConnectedDevice, ConnectedVJoy};
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::{MainThread, NoticeHub};
use gremlin_core::owners::FileOwner;
use gremlin_ui::backends::options_window::{
    ProcessList, RowOption, RustOptionsWindowBackend, StartupEntry,
};

use super::program_calls::Unsaved;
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
    api_over(dir, backend, |config| config, None)
}

/// The same, with the settings owner `wrap` makes of the real one and a device source.
fn api_over(
    dir: &Path,
    backend: usize,
    wrap: impl FnOnce(Arc<dyn ConfigOwner>) -> Arc<dyn ConfigOwner>,
    devices: Option<Arc<dyn DeviceSource>>,
) -> (Arc<ControlApi>, Arc<Config>) {
    api_in_mode(dir, backend, wrap, devices, true)
}

/// [`api_over`] in test mode or in the normal program (`test_mode` false).
fn api_in_mode(
    dir: &Path,
    backend: usize,
    wrap: impl FnOnce(Arc<dyn ConfigOwner>) -> Arc<dyn ConfigOwner>,
    devices: Option<Arc<dyn DeviceSource>>,
    test_mode: bool,
) -> (Arc<ControlApi>, Arc<Config>) {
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
    let owner = wrap(Arc::clone(&config) as Arc<dyn ConfigOwner>);
    let hub = Arc::clone(&notices);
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
            window: Arc::new(BackendAt(backend)),
            test_mode,
            options: Some(window),
            devices,
            program: None,
            notices: Some(hub),
            idle_steps: Vec::new(),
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
            // The saved answer comes from fake settings that never changed, so it shows the old
            // value. The Rust answer shows the new one, which is what the setting was changed to.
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
        assert_eq!(
            got["error"],
            json!("The program's window isn't ready yet. Wait a moment, then try again.")
        );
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

/// A settings owner that fails on demand, as an unreadable `configuration.json` would.
struct Failing {
    inner: Arc<dyn ConfigOwner>,
    value: AtomicBool,
    set: AtomicBool,
}

impl Failing {
    fn new(inner: Arc<dyn ConfigOwner>) -> Arc<Self> {
        Arc::new(Self {
            inner,
            value: AtomicBool::new(false),
            set: AtomicBool::new(false),
        })
    }
}

impl FileOwner for Failing {
    fn owner_name(&self) -> &'static str {
        self.inner.owner_name()
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        self.inner.owned_paths()
    }
    fn flush(&self) {
        self.inner.flush();
    }
}

impl ConfigOwner for Failing {
    fn value(&self, s: &str, g: &str, n: &str) -> gremlin_core::error::Result<Setting> {
        if self.value.load(Ordering::SeqCst) {
            return Err(GremlinError::gremlin("the file is damaged"));
        }
        self.inner.value(s, g, n)
    }
    fn set(&self, s: &str, g: &str, n: &str, value: Setting) -> gremlin_core::error::Result<()> {
        if self.set.load(Ordering::SeqCst) {
            return Err(GremlinError::plugin("cannot write"));
        }
        self.inner.set(s, g, n, value)
    }
    fn exists(&self, s: &str, g: &str, n: &str) -> bool {
        self.inner.exists(s, g, n)
    }
    fn data_type(&self, s: &str, g: &str, n: &str) -> gremlin_core::error::Result<PropertyType> {
        self.inner.data_type(s, g, n)
    }
    fn sections(&self) -> Vec<String> {
        self.inner.sections()
    }
    fn groups(&self, s: &str) -> Vec<String> {
        self.inner.groups(s)
    }
    fn entries(&self, s: &str, g: &str) -> Vec<String> {
        self.inner.entries(s, g)
    }
    fn description(&self, s: &str, g: &str, n: &str) -> gremlin_core::error::Result<String> {
        self.inner.description(s, g, n)
    }
    fn properties(
        &self,
        s: &str,
        g: &str,
        n: &str,
    ) -> gremlin_core::error::Result<Map<String, Value>> {
        self.inner.properties(s, g, n)
    }
}

#[test]
fn an_owner_error_answers_as_python_answers_an_unexpected_fault() {
    let dir = temp_dir("fault");
    let handle: Arc<std::sync::Mutex<Option<Arc<Failing>>>> = Arc::default();
    let keep = Arc::clone(&handle);
    let (api, _) = api_over(
        &dir,
        0,
        move |inner| {
            let failing = Failing::new(inner);
            *keep.lock().unwrap() = Some(Arc::clone(&failing));
            failing
        },
        None,
    );
    let failing = handle.lock().unwrap().clone().unwrap();
    // option.get: the error's own text, code failed.
    failing.value.store(true, Ordering::SeqCst);
    let got = api.dispatch("option.get", Some(&json!({"key": "global/general/debug"})));
    assert_eq!(got["error"], json!("the file is damaged"));
    assert_eq!(got["code"], json!("failed"));
    failing.value.store(false, Ordering::SeqCst);
    // option.set: the owner's own error in the program's words (no class name, 01 section 12
    // question 13 a), not "The setting was not changed.".
    failing.set.store(true, Ordering::SeqCst);
    let set = json!({"key": "global/general/debug", "value": "more"});
    let got = api.dispatch("option.set", Some(&set));
    assert_eq!(got["error"], json!("cannot write"));
    assert_eq!(got["code"], json!("failed"));
    failing.set.store(false, Ordering::SeqCst);
    assert_eq!(api.dispatch("option.set", Some(&set))["ok"], json!(true));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn option_get_reads_the_stored_value_where_a_custom_row_shares_the_key() {
    let dir = temp_dir("row");
    let (api, config) = api(&dir, 0);
    let key = "global/general/refresh-axis-on-activation";
    config
        .set(
            "global",
            "general",
            "refresh-axis-on-activation",
            Setting::Bool(true),
        )
        .unwrap();
    let got = api.dispatch("option.get", Some(&json!({ "key": key })));
    assert_eq!(got["result"]["value"], json!(true), "{got}");
    let _ = std::fs::remove_dir_all(dir);
}

/// What the `devices` call reads, from one golden scenario.
struct FakeDevices {
    plugged: Vec<OutsideDevice>,
    known: Vec<Map<String, Value>>,
    /// The naming rule's answers by guid; a device not listed is named by its own name.
    shown: std::collections::HashMap<String, String>,
}

impl FakeDevices {
    fn from(scenario: &Value) -> Arc<Self> {
        let number = |v: &Value| v.as_i64().unwrap_or_default();
        let plugged = scenario["plugged"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| OutsideDevice {
                name: d["name"].as_str().unwrap().to_owned(),
                live: LiveDevice {
                    guid: d["guid"].as_str().unwrap().to_owned(),
                    axis_count: number(&d["axes"]),
                    button_count: number(&d["buttons"]),
                    hat_count: number(&d["hats"]),
                    axis_indices: Vec::new(),
                    is_virtual: d["virtual"] == json!(true),
                    vjoy_id: number(&d["vjoy_id"]),
                },
            })
            .collect();
        let known = scenario["known"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_object().unwrap().clone())
            .collect();
        Arc::new(Self {
            plugged,
            known,
            shown: std::collections::HashMap::new(),
        })
    }
}

impl DeviceSource for FakeDevices {
    fn shown_name(&self, guid: &str) -> String {
        self.shown.get(guid).cloned().unwrap_or_else(|| {
            self.plugged
                .iter()
                .find(|d| d.live.guid == guid)
                .map(|d| d.name.clone())
                .unwrap_or_default()
        })
    }
    fn plugged(&self) -> Vec<OutsideDevice> {
        self.plugged.clone()
    }
    fn known(&self) -> Vec<Map<String, Value>> {
        self.known.clone()
    }
    fn context(&self) -> DeviceContext {
        DeviceContext {
            sticks: self
                .plugged
                .iter()
                .filter(|d| !d.live.is_virtual)
                .map(|d| ConnectedDevice {
                    guid: d.live.guid.clone(),
                    name: d.name.clone(),
                })
                .collect(),
            vjoys: self
                .plugged
                .iter()
                .filter(|d| d.live.is_virtual)
                .map(|d| ConnectedVJoy {
                    vjoy_id: d.live.vjoy_id as u32,
                    guid: d.live.guid.clone(),
                    name: d.name.clone(),
                })
                .collect(),
            ..DeviceContext::default()
        }
    }
}

#[test]
fn the_devices_call_lists_devices_as_python_does() {
    let dir = temp_dir("devices");
    let scenarios = golden()["devices"].as_array().unwrap().clone();
    assert!(scenarios.len() >= 2);
    for scenario in scenarios {
        let source = FakeDevices::from(&scenario);
        let (api, _) = api_over(&dir, 0, |c| c, Some(source));
        let got = api.dispatch("devices", None);
        assert_eq!(got, same_shape(&scenario["answer"]), "{scenario}");
    }
    // Before the program gives the lists the call waits, as the others do.
    let (api, _) = api(&dir, 0);
    assert_eq!(api.dispatch("devices", None)["code"], json!("not_ready"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_devices_call_names_each_device_by_the_one_naming_rule() {
    // 02 S151. Fails on the old code: the reply gave the driver's name ("vJoy Device" for all
    // three vJoy devices, the old name after a rename).
    let dir = temp_dir("devices-names");
    let guid = |n: u32| format!("11111111-2222-3333-4444-00000000000{n}");
    let dev = |n: u32, name: &str, virt: bool| OutsideDevice {
        name: name.to_owned(),
        live: LiveDevice {
            guid: guid(n),
            is_virtual: virt,
            vjoy_id: if virt { i64::from(n) } else { 0 },
            ..LiveDevice::default()
        },
    };
    let plugged = vec![
        dev(1, "vJoy Device", true),
        dev(2, "vJoy Device", true),
        dev(3, "Probe Stick", false),
    ];
    let shown = [
        (guid(1), "vJoy Device 1"),
        (guid(2), "vJoy Device 2"),
        (guid(3), "Renamed Probe"),
    ]
    .into_iter()
    .map(|(g, n)| (g, n.to_owned()))
    .collect();
    let source = Arc::new(FakeDevices {
        plugged,
        known: Vec::new(),
        shown,
    });
    let (api, _) = api_over(&dir, 0, |c| c, Some(source));
    let got = api.dispatch("devices", None);
    let names: Vec<&str> = got["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["vJoy Device 1", "vJoy Device 2", "Renamed Probe"],
        "{got}"
    );
    assert_eq!(got["result"][2]["label"], json!("Renamed Probe"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_qt_log_call_gives_the_lines_since_the_start_or_a_marker() {
    // 13 S54, through the real writer and the call's dispatch. Fails on the old code: no
    // `qt.log` call ("unknown_call"), the lines were only in the file.
    let dir = temp_dir("qtlog");
    let (api, _) = api(&dir, 0);
    let before = api.dispatch("qt.log", Some(&json!({})));
    assert!(before["ok"].as_bool().unwrap_or(true), "{before}");
    let marker = before["result"]["next"].as_u64().unwrap();
    // A tiny file size: the file rotates after every line, the call still has them all.
    let tiny = gremlin_core::log_file::Limits {
        max_bytes: 10,
        copies: 1,
    };
    let mut log = super::super::qt_log::QtLog::open(
        &dir,
        gremlin_core::log_file::limits::fixed(tiny),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    );
    log.write_chunk(b"qml: QtLogCallTest binding loop one\r\nqml: QtLogCallTest two\nhalf");
    log.write_chunk(b" a line\n");
    let got = api.dispatch("qt.log", Some(&json!({"after": marker})));
    let lines: Vec<String> = got["result"]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap().to_owned())
        .collect();
    let mine: Vec<&String> = lines
        .iter()
        .filter(|l| l.contains("QtLogCallTest") || l.ends_with("half a line"))
        .collect();
    assert_eq!(mine.len(), 3, "{lines:?}");
    // Each line has the time (`YYYY-MM-DD HH:MM:SS `) and loses its carriage return.
    assert!(mine[0].ends_with("qml: QtLogCallTest binding loop one"));
    assert_eq!(mine[0].as_bytes()[19], b' ');
    assert!(mine[1].ends_with("qml: QtLogCallTest two"));
    assert!(mine[2].ends_with("half a line"));
    // The marker the answer gives goes past them; the oldest kept is not after it.
    let next = got["result"]["next"].as_u64().unwrap();
    assert!(next >= marker + 3);
    assert!(got["result"]["first"].as_u64().unwrap() <= marker);
    let later = api.dispatch("qt.log", Some(&json!({"after": next})));
    let none = later["result"]["lines"].as_array().unwrap();
    assert!(none
        .iter()
        .all(|l| !l.as_str().unwrap().contains("QtLogCallTest")));
    // A marker past the end gives nothing; a negative one is refused.
    let far = api.dispatch("qt.log", Some(&json!({"after": 1_000_000_000u64})));
    assert_eq!(far["result"]["lines"], json!([]));
    assert_eq!(
        api.dispatch("qt.log", Some(&json!({"after": -1})))["code"],
        json!("bad_args")
    );
    let _ = std::fs::remove_dir_all(dir);
}

// --- control API batch 1 ---------------------------------------------------------------

/// The calls over plain settings, with the program's facts, a notice hub and settle steps.
fn batch_api(
    dir: &Path,
    program: Option<ProgramParts>,
    idle_steps: Vec<waits::IdleStep>,
    test_mode: bool,
) -> (Arc<ControlApi>, Arc<dyn NoticeHub>) {
    batch_api_over(dir, program, idle_steps, test_mode, Arc::new(BackendAt(0)))
}

/// [`batch_api`] over the main window `window`.
fn batch_api_over(
    dir: &Path,
    program: Option<ProgramParts>,
    idle_steps: Vec<waits::IdleStep>,
    test_mode: bool,
    window: Arc<dyn MainWindowCalls>,
) -> (Arc<ControlApi>, Arc<dyn NoticeHub>) {
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    ));
    let main = Arc::new(MainJobs::default());
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(main as Arc<dyn MainThread>));
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(
        &api,
        Parts {
            config,
            history: None,
            logs_dir: Some(dir.to_path_buf()),
            backend: 0,
            window,
            test_mode,
            options: None,
            devices: None,
            program,
            notices: Some(Arc::clone(&hub)),
            idle_steps,
        },
    );
    (api, hub)
}

fn facts(
    dir: &Path,
    quits: Arc<std::sync::atomic::AtomicUsize>,
    unsaved: Arc<std::sync::Mutex<Unsaved>>,
) -> ProgramParts {
    let exe = dir.join("gremlin_platforms.exe");
    std::fs::write(&exe, b"exe").unwrap();
    ProgramParts {
        version: "2.0.6".into(),
        release: "R2".into(),
        commit: String::new(),
        exe,
        paths: vec![("logs".into(), dir.join("logs"))],
        restart: Arc::new(AtomicBool::new(false)),
        quit: Arc::new(move || {
            quits.fetch_add(1, Ordering::SeqCst);
        }),
        unsaved: Arc::new(move |_| Ok(unsaved.lock().unwrap().clone())),
        exiting: AtomicBool::new(false),
        next_start: Arc::new(|_| {}),
    }
}

// Fails on the old code: program.version, program.paths, program.exit and program.restart
// were not registered (`unknown_call`).
#[test]
fn the_program_calls_answer_and_check_before_quitting() {
    let dir = temp_dir("program");
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved::default()));
    let (api, _) = batch_api(
        &dir,
        Some(facts(&dir, Arc::clone(&quits), Arc::clone(&unsaved))),
        Vec::new(),
        true,
    );
    let got = api.dispatch("program.version", None);
    assert_eq!(got["result"]["version"], "2.0.6");
    assert_eq!(got["result"]["release"], "R2");
    assert_eq!(got["result"]["commit"], Value::Null);
    assert_eq!(
        got["result"]["api_version"],
        json!(gremlin_core::control::PROTOCOL_VERSION)
    );
    assert_eq!(got["result"]["built"].as_str().unwrap().len(), 20);
    let got = api.dispatch("program.paths", None);
    assert_eq!(
        got["result"]["logs"],
        json!(dir.join("logs").display().to_string())
    );
    assert!(got["result"]["exe"]
        .as_str()
        .unwrap()
        .ends_with("gremlin_platforms.exe"));
    // Restart is refused in test mode (6a); both flags at once are refused.
    assert_eq!(api.dispatch("program.restart", None)["code"], "refused");
    assert_eq!(
        api.dispatch(
            "program.exit",
            Some(&json!({"save": true, "discard": true}))
        )["code"],
        "bad_args"
    );
    // Unsaved edits in a window: busy, naming it, and nothing quits (user 2a). The old code
    // only knew the profile, so a tool window's edits were lost without a word.
    *unsaved.lock().unwrap() = Unsaved {
        profile: false,
        windows: vec!["Calibrate".into()],
        busy: Vec::new(),
    };
    let got = api.dispatch("program.exit", None);
    assert_eq!(got["code"], "busy");
    assert!(got["error"].as_str().unwrap().contains("\"Calibrate\""));
    // Saving the profile doesn't save a window's edits: still busy.
    let got = api.dispatch("program.exit", Some(&json!({"save": true})));
    assert_eq!(got["code"], "busy");
    // The profile's own changes and the window both named.
    *unsaved.lock().unwrap() = Unsaved {
        profile: true,
        windows: vec!["Calibrate".into()],
        busy: Vec::new(),
    };
    let got = api.dispatch("program.exit", None);
    assert_eq!(got["code"], "busy");
    let text = got["error"].as_str().unwrap();
    assert!(text.contains("the open profile") && text.contains("\"Calibrate\""));
    assert_eq!(quits.load(Ordering::SeqCst), 0);
    // discard: true ends it anyway, without asking (a caller in the program: the quit
    // starts once the answer is back with it).
    let got = api.dispatch("program.exit", Some(&json!({"discard": true})));
    assert_eq!(got["result"]["exiting"], true);
    assert_eq!(got["result"]["discarded"], true);
    assert_eq!(quits.load(Ordering::SeqCst), 1);
    // Without the program's facts the calls answer not ready.
    let (bare, _) = batch_api(&dir, None, Vec::new(), false);
    assert_eq!(bare.dispatch("program.version", None)["code"], "not_ready");
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S61 (changed 2026-12-24): while a window can't let the program end (the update window
// converting, 16 S294), program.exit and program.restart are busy with its own words even with
// discard: true, and nothing quits; once it is done, discard ends the program. Fails on the old
// code: program.exit asked only hasUnsavedWork(), so discard: true ended the program in the
// middle of a conversion, and without discard the words were "Unsaved changes in ..." (gap
// Q1-CONV-S61).
#[test]
fn a_busy_window_keeps_the_program_from_ending_even_with_discard() {
    let dir = temp_dir("program-busy");
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved {
        profile: false,
        windows: vec!["Update your files for the Binding Flow Editor".into()],
        busy: vec!["The files are being converted.".into()],
    }));
    let (api, _) = batch_api(
        &dir,
        Some(facts(&dir, Arc::clone(&quits), Arc::clone(&unsaved))),
        Vec::new(),
        false,
    );
    for (call, args) in [
        ("program.exit", None),
        ("program.exit", Some(json!({"discard": true}))),
        ("program.exit", Some(json!({"save": true}))),
        ("program.restart", Some(json!({"discard": true}))),
    ] {
        let got = api.dispatch(call, args.as_ref());
        assert_eq!(got["code"], "busy", "{call} {args:?}: {got}");
        assert_eq!(got["error"], "The files are being converted.", "{got}");
    }
    assert_eq!(quits.load(Ordering::SeqCst), 0);
    *unsaved.lock().unwrap() = Unsaved::default();
    let got = api.dispatch("program.exit", Some(&json!({"discard": true})));
    assert_eq!(got["result"]["exiting"], true, "{got}");
    assert_eq!(quits.load(Ordering::SeqCst), 1);
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S135: program.restart {qt_env} gives the next start Qt switches from the checked list only,
// logged with who asked and kept with the quit. Fails on the old code: qt_env was no argument of
// program.restart (bad_args) and nothing reached the next start.
#[test]
fn a_restart_takes_qt_switches_from_the_checked_list_for_the_next_start_only() {
    use crate::start_flags::NextStart;
    let dir = temp_dir("restart-qt-env");
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved::default()));
    let mut program = facts(&dir, Arc::clone(&quits), unsaved);
    let asked = Arc::new(std::sync::Mutex::new(Vec::<NextStart>::new()));
    let kept = Arc::clone(&asked);
    program.next_start = Arc::new(move |next| kept.lock().unwrap().push(next));
    let restart = Arc::clone(&program.restart);
    let (api, _) = batch_api(&dir, Some(program), Vec::new(), false);
    // A name off the list and a slow switch are refused; a value the switch doesn't take is
    // bad_args. Nothing quits and nothing reaches the next start.
    for (qt_env, code) in [
        (json!({"QSG_INFO": "1"}), "refused"),
        (json!({"QV4_MM_AGGRESSIVE_GC": "1"}), "refused"),
        (json!({"QSG_SAMPLES": "3"}), "bad_args"),
        (json!({"QSG_SAMPLES": true}), "bad_args"),
    ] {
        let got = api.dispatch("program.restart", Some(&json!({ "qt_env": qt_env })));
        assert_eq!(got["code"], code, "{qt_env}: {got}");
    }
    assert_eq!(quits.load(Ordering::SeqCst), 0);
    assert!(asked.lock().unwrap().is_empty());
    let got = api.dispatch(
        "program.restart",
        Some(&json!({"qt_env": {"QSG_RENDER_LOOP": "basic", "QSG_SAMPLES": 4}})),
    );
    assert_eq!(
        got["result"]["qt_env"],
        json!({"QSG_RENDER_LOOP": "basic", "QSG_SAMPLES": "4"}),
        "{got}"
    );
    // A caller in the program: the quit, the restart and the next start once the answer is back.
    assert_eq!(quits.load(Ordering::SeqCst), 1);
    assert!(restart.load(Ordering::SeqCst));
    let next = asked
        .lock()
        .unwrap()
        .pop()
        .expect("the next start was kept");
    assert_eq!(
        next.qt_env,
        [
            ("QSG_RENDER_LOOP".to_owned(), "basic".to_owned()),
            ("QSG_SAMPLES".to_owned(), "4".to_owned())
        ]
    );
    assert_eq!(next.qml_debug, None);
    assert_eq!(next.asked_by, super::program_calls::RESTART_ASKED_BY);
    let _ = std::fs::remove_dir_all(dir);
}

// Fails on the old code (M11): the quit started on a 300 ms timer whatever happened to the
// answer, the restart flag was set before the timer, and an exit in the middle of a batch let
// the later calls run while the program quit.
#[test]
fn an_exit_quits_after_its_answer_is_written_and_only_last_in_a_batch() {
    let dir = temp_dir("exit-after");
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved::default()));
    let program = facts(&dir, Arc::clone(&quits), unsaved);
    let restart = Arc::clone(&program.restart);
    let (api, _) = batch_api(&dir, Some(program), Vec::new(), false);
    let early = json!({"call": "api.batch", "args": {"calls": [
        {"call": "program.restart"}, {"call": "program.version"}
    ]}});
    assert_eq!(api.handle_request(&early)["code"], "bad_args");
    let last = json!({"call": "api.batch", "args": {"calls": [
        {"call": "program.version"}, {"call": "program.restart"}
    ]}});
    let got = api.handle_request(&last);
    assert_eq!(
        got["result"]["results"][1]["result"]["exiting"], true,
        "{got}"
    );
    // Nothing quits, and no restart is armed, until the server has written the answer.
    gremlin_core::sync::Event::new().wait_timeout(std::time::Duration::from_millis(400));
    assert_eq!(quits.load(Ordering::SeqCst), 0);
    assert!(!restart.load(Ordering::SeqCst));
    api.answered();
    assert_eq!(quits.load(Ordering::SeqCst), 1);
    assert!(restart.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(dir);
}

// Fails on the old code: there was no events.tail.
#[test]
fn events_tail_follows_the_notices_and_the_log_marks() {
    use gremlin_core::notices::{Notice, Origin, Topic};
    let dir = temp_dir("events");
    let (api, hub) = batch_api(&dir, None, Vec::new(), false);
    let start = api.dispatch("events.tail", None)["result"]["next"]
        .as_u64()
        .unwrap();
    hub.send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    hub.send(Notice::ModeDeleted("Two".into()), Origin::Rust);
    api.dispatch("log.mark", Some(&json!({"text": "here"})));
    let got = api.dispatch("events.tail", Some(&json!({"after": start})));
    let kinds: Vec<&str> = got["result"]["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, vec!["profileChanged", "modeDeleted", "mark"]);
    let only = api.dispatch(
        "events.tail",
        Some(&json!({"after": start, "kinds": ["modeDeleted"]})),
    );
    assert_eq!(only["result"]["events"][0]["data"], "Two");
    assert_eq!(only["result"]["events"].as_array().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

// Fails on the old code: the description did not say that `line` is null when a file's start
// was not read (13 S155).
#[test]
fn log_since_says_when_line_is_null() {
    assert!(log_calls::since_spec().summary.contains("line is null"));
}

// Fails on the old code: log.mark, log.since and the log call's errors view didn't exist.
#[test]
fn log_marks_since_and_the_errors_view() {
    let dir = temp_dir("logmark");
    let (api, _) = batch_api(&dir, None, Vec::new(), false);
    let log = dir.join("system.log");
    std::fs::write(&log, "2026-12-19 20:00:00,000       INFO before\n").unwrap();
    let mark = api.dispatch("log.mark", None)["result"]["mark"]
        .as_u64()
        .unwrap();
    assert_eq!(mark, std::fs::metadata(&log).unwrap().len());
    let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
    std::io::Write::write_all(
        &mut file,
        b"2026-12-19 20:00:01,000      ERROR it broke\n2026-12-19 20:00:02,000       INFO fine\n",
    )
    .unwrap();
    drop(file);
    let got = api.dispatch("log.since", Some(&json!({"after": mark})));
    assert_eq!(got["result"]["lines"].as_array().unwrap().len(), 2);
    let got = api.dispatch(
        "log.since",
        Some(&json!({"after": mark, "contains": "broke"})),
    );
    assert_eq!(
        got["result"]["lines"],
        json!(["2026-12-19 20:00:01,000      ERROR it broke"])
    );
    // Without `after`, log.since is a search (S155) and answers ok.
    assert!(api.dispatch("log.since", None)["result"]["lines"].is_array());
    let got = api.dispatch("log", Some(&json!({"which": "errors"})));
    assert_eq!(
        got["result"]["lines"],
        json!(["2026-12-19 20:00:01,000      ERROR it broke"])
    );
    assert!(got["result"]["qt"].is_array());
    // S65: the qt.log marker and the Health count (null: no Health in a test).
    assert!(got["result"]["next"].is_u64(), "{got}");
    assert_eq!(got["result"]["health"], Value::Null);
    let _ = std::fs::remove_dir_all(dir);
}

// Fails on the old code: wait.until didn't exist, and any waiting call held the one-call
// lock (another caller answered busy).
#[test]
fn wait_until_polls_a_read_call_and_lets_other_calls_run() {
    let dir = temp_dir("waituntil");
    let (api, _) = batch_api(&dir, None, Vec::new(), false);
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    api.register(
        "t.count",
        CallSpec::new("Counts its reads.").reads(),
        Arc::new(move |_| Ok(json!({"n": seen.fetch_add(1, Ordering::SeqCst) + 1}))),
    );
    api.register(
        "t.write",
        CallSpec::new("Writes."),
        Arc::new(|_| Ok(json!({"n": 1}))),
    );
    let got = api.dispatch(
        "wait.until",
        Some(&json!({"what": "t.count", "field": "n", "equals": 3, "interval_ms": 10})),
    );
    assert_eq!(got["result"]["met"], true, "{got}");
    assert_eq!(got["result"]["value"], 3);
    assert_eq!(
        api.dispatch("wait.until", Some(&json!({"what": "t.write"})))["code"],
        "refused"
    );
    assert_eq!(
        api.dispatch("wait.until", Some(&json!({"what": "no.such"})))["code"],
        "unknown_call"
    );
    // A wait that isn't met times out in real time, while another call still runs.
    let (tx, rx) = std::sync::mpsc::channel();
    let waiter = Arc::clone(&api);
    let _thread = gremlin_core::threads::start(
        "ctl test wait.until",
        move || {
            let _ = tx.send(waiter.dispatch(
                "wait.until",
                Some(&json!({"what": "t.count", "field": "n", "equals": -1, "timeout_s": 0.5})),
            ));
        },
        None,
    )
    .unwrap();
    gremlin_core::sync::Event::new().wait_timeout(std::time::Duration::from_millis(100));
    assert_eq!(api.dispatch("t.write", None)["ok"], true);
    let got = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    assert_eq!(got["code"], "timeout", "{got}");
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S148 (answer 8 a): wait.until follows `session.replay {status: true}`, a call that
// reads only with that argument. Fails on the old code: `reads_when` didn't exist (this test
// did not compile there), and wait.until refused any call not read-only by its name.
#[test]
fn wait_until_polls_a_call_that_reads_with_an_argument() {
    let dir = temp_dir("waitreadswhen");
    let (api, _) = batch_api(&dir, None, Vec::new(), false);
    api.register(
        "t.both",
        CallSpec::new("Writes, or reads with status.")
            .reads_when("status")
            .arg("status", Arg::new(ArgType::Bool)),
        Arc::new(|args| Ok(json!({"running": args.get("status").is_none()}))),
    );
    let got = api.dispatch(
        "wait.until",
        Some(&json!({
            "what": "t.both",
            "args": {"status": true},
            "field": "running",
            "equals": false,
        })),
    );
    assert_eq!(got["result"]["met"], true, "{got}");
    for args in [json!({}), json!({"status": false})] {
        let refused = api.dispatch("wait.until", Some(&json!({"what": "t.both", "args": args})));
        assert_eq!(refused["code"], "refused", "{args}: {refused}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

// Fails on the old code: wait.idle, the `wait: true` flag and api.batch didn't exist.
#[test]
fn wait_idle_the_wait_flag_and_the_batch() {
    let dir = temp_dir("waitidle");
    let settled = Arc::new(AtomicBool::new(true));
    let steps_seen = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (flag, seen) = (Arc::clone(&settled), Arc::clone(&steps_seen));
    let step: waits::IdleStep = Arc::new(move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
        flag.load(Ordering::SeqCst)
    });
    let (api, _) = batch_api(&dir, None, vec![step], false);
    assert_eq!(api.dispatch("wait.idle", None)["result"]["idle"], true);
    assert_eq!(steps_seen.load(Ordering::SeqCst), 1);
    settled.store(false, Ordering::SeqCst);
    assert_eq!(
        api.dispatch("wait.idle", Some(&json!({"timeout_s": 0.1})))["code"],
        "timeout"
    );
    // `wait: true` is declared on the calls that change things, and runs the same settle.
    let help = api.calls_list();
    let takes_wait = |name: &str| {
        help.as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == name && c["args"].get("wait").is_some())
    };
    assert!(takes_wait("option.set") && takes_wait("command.run") && takes_wait("profile.save"));
    assert!(!takes_wait("option.get"));
    // api.batch through the registered call.
    let got = api.dispatch(
        "api.batch",
        Some(&json!({"calls": [
            {"call": "program.version"},
            {"call": "log.mark", "args": {"text": "b"}}
        ]})),
    );
    assert_eq!(got["result"]["failed_at"], 0, "{got}");
    assert_eq!(got["result"]["results"][1]["ok"], true);
    let _ = std::fs::remove_dir_all(dir);
}

/// 6a (control API batch 2): outside test mode `option.set` refuses HidHide's saved setup and
/// "HidHide on start" (the program applies them to the real driver) and `command.run` refuses
/// the command that turns the displays off; test mode and the HidHide window's own places are
/// not refused. On the old code both calls went on (option.set to its own answer, command.run
/// to the window), so `refused` is new.
#[test]
fn the_back_doors_to_hidhide_and_the_displays_are_closed_outside_test_mode() {
    let dir = temp_dir("back-doors");
    let (api, _config) = api_in_mode(&dir, 0, |config| config, None, false);
    for key in [
        "display/hidhide/cloak",
        "display/hidhide/list-mode",
        "display/hidhide/hidden-devices",
        "display/hidhide/games",
        "display/hidhide/managed",
        "global/general/hidhide-on-start",
    ] {
        let answer = api.dispatch("option.set", Some(&json!({"key": key, "value": "on"})));
        assert_eq!(answer["code"], json!("refused"), "{key}: {answer}");
    }
    // A place the window keeps for itself, and any other setting, are not this rule's.
    let place = api.dispatch(
        "option.set",
        Some(&json!({"key": "display/hidhide/window-width", "value": 3})),
    );
    assert_ne!(place["code"], json!("refused"), "{place}");
    for id in [
        "tray.displays_off",
        "ssm.turnDisplaysOffNow",
        "Turn displays off now",
    ] {
        let answer = api.dispatch("command.run", Some(&json!({"id": id})));
        assert_eq!(answer["code"], json!("refused"), "{id}: {answer}");
    }
    let other = api.dispatch("command.run", Some(&json!({"id": "file.load"})));
    assert_ne!(other["code"], json!("refused"), "{other}");
    let (test_api, _config) = api_in_mode(&dir, 0, |config| config, None, true);
    let in_test = test_api.dispatch("command.run", Some(&json!({"id": "tray.displays_off"})));
    assert_ne!(in_test["code"], json!("refused"), "{in_test}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fails on the code before FT-OPENIDS (S143): `commands` listed only the menu's rows, with no
/// `open_ids` beside them. The open ids come from the Backend's own `open_id_list` (gap
/// FT-OPENIDS-RUN; the Backend's rules are tested in `main_window/backend/open_ids/tests.rs`).
#[test]
fn commands_lists_the_open_ids_beside_the_menu_commands() {
    let dir = temp_dir("open-ids");
    let (api, _) = api(&dir, 0);
    let help = api.calls_list();
    let call = help
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "commands")
        .unwrap();
    assert!(call["summary"].as_str().unwrap().contains("open_ids"));
    let _ = std::fs::remove_dir_all(&dir);
}

// --- the save's question (13 S61; 04 S11) ------------------------------------------------

/// The main window's save over the real open profile (`ProfileHost`): its path, the unfinished
/// boxes and the owner's save, as the `Backend`'s `profile_path`, `unfinished_boxes` and
/// `save_profile` reach them.
struct ProfileWindow(Arc<crate::profile_host::ProfileHost>);

impl MainWindowCalls for ProfileWindow {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        Ok(match name {
            "profile_path" => json!(self
                .0
                .profile_path()
                .map(|p| p.display().to_string())
                .unwrap_or_default()),
            "unfinished_boxes" => json!(self.0.unfinished_boxes()),
            "save_profile" => {
                json!(self
                    .0
                    .save(Path::new(args[0].as_str().unwrap_or_default()))
                    .is_ok())
            }
            other => panic!("unexpected call {other}"),
        })
    }
}

/// The profile host scenarios' ops.xml opened from its file: four unfinished boxes (a Play
/// Sound, two Text to Speech, one of them only its lane holds, and a Run Command).
fn ops_profile(tag: &str) -> (crate::profile_host::tests::World, PathBuf) {
    let expected: Value = serde_json::from_slice(
        &std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("src/profile_host/testdata/expected.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let text = expected["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|s| s["files"]["ops.xml"].as_str())
        .unwrap()
        .to_owned();
    let world = crate::profile_host::tests::world(tag, 0);
    let path = world.dir.0.join("ops.xml");
    std::fs::write(&path, text).unwrap();
    world.host.load(&path).unwrap();
    world.host.set_profile_path(Some(path.clone()));
    (world, path)
}

/// The window's own list and the API's name the same boxes with the same first errors, in the
/// same order (one rule, `ProfileModel::unfinished_in_scope`).
fn same_boxes_as_the_window(world: &crate::profile_host::tests::World, left_out: &[String]) {
    let window = world.host.unfinished_actions();
    assert_eq!(window.len(), 4, "{window:?}");
    assert_eq!(left_out.len(), window.len(), "{left_out:?}");
    for (api, shown) in left_out.iter().zip(&window) {
        let (_, error) = shown.split_once(": ").unwrap();
        assert!(api.ends_with(&format!(": {error}")), "{api} / {shown}");
    }
    assert!(
        left_out.contains(
            &"Text to Speech in Button 2 (Default): The text field is empty. Type some text."
                .to_owned()
        ),
        "{left_out:?}"
    );
    assert!(
        left_out.contains(
            &"Text to Speech (Default): The text field is empty. Type some text.".to_owned()
        ),
        "a box only its lane holds is named by its mode: {left_out:?}"
    );
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

// 13 S61 (changed 2026-12-24; 04 S11): profile.save of a profile with unfinished boxes is busy,
// naming each "<box name> in <control> (<mode>): <first error>", and nothing is saved or
// changed; with without_unfinished: true it saves without them, as the window's "Save without
// them" does, and lists them. Fails on the old code: profile.save saved at once and dropped the
// four boxes without a word (the GI report's gap).
#[test]
fn profile_save_names_the_unfinished_boxes_and_saves_without_them_only_when_told() {
    let dir = temp_dir("save-unfinished");
    let (world, path) = ops_profile("ctl-save-unfinished");
    let before = std::fs::read(&path).unwrap();
    let (api, _) = batch_api_over(
        &dir,
        None,
        Vec::new(),
        true,
        Arc::new(ProfileWindow(Arc::clone(&world.host))),
    );
    let got = api.dispatch("profile.save", Some(&json!({})));
    assert_eq!(got["code"], "busy", "{got}");
    let text = got["error"].as_str().unwrap();
    assert!(
        text.starts_with(
            "The profile wasn't saved: 4 boxes aren't finished and would be left out: "
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "Text to Speech in Button 2 (Default): The text field is empty. Type some text;"
        ),
        "{text}"
    );
    assert!(
        text.ends_with("Finish them first, or give without_unfinished: true to save without them."),
        "{text}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing was saved");
    assert_eq!(world.host.unfinished_actions().len(), 4, "nothing changed");
    // "Save without them".
    let got = api.dispatch("profile.save", Some(&json!({"without_unfinished": true})));
    assert_eq!(got["result"]["saved"], true, "{got}");
    assert_eq!(got["result"]["profile"], json!(path.display().to_string()));
    let left_out = texts(&got["result"]["left_out"]);
    // The open profile no longer has them; the window's list is read from the file's copy.
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(
        !saved.contains("aaaaaaaa-0000-4000-8000-000000000007"),
        "left out of the file"
    );
    assert!(world.host.unfinished_actions().is_empty());
    let (again, _) = ops_profile("ctl-save-unfinished-list");
    same_boxes_as_the_window(&again, &left_out);
    // A profile with nothing unfinished saves at once, leaving nothing out.
    let got = api.dispatch("profile.save", Some(&json!({})));
    assert_eq!(got["result"]["left_out"], json!([]), "{got}");
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S61 (changed 2026-12-24; 04 S11): program.exit {save: true} asks the save's question first:
// busy naming the unfinished boxes, nothing saved and the program not ended, unless
// without_unfinished: true (then it saves without them, lists them and ends) or discard: true.
// Fails on the old code: the save dropped the boxes without a word and the program ended.
#[test]
fn program_exit_with_save_names_the_unfinished_boxes_first() {
    let dir = temp_dir("exit-unfinished");
    let (world, path) = ops_profile("ctl-exit-unfinished");
    let before = std::fs::read(&path).unwrap();
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved {
        profile: true,
        windows: Vec::new(),
        busy: Vec::new(),
    }));
    let (api, _) = batch_api_over(
        &dir,
        Some(facts(&dir, Arc::clone(&quits), Arc::clone(&unsaved))),
        Vec::new(),
        true,
        Arc::new(ProfileWindow(Arc::clone(&world.host))),
    );
    let got = api.dispatch("program.exit", Some(&json!({"save": true})));
    assert_eq!(got["code"], "busy", "{got}");
    let text = got["error"].as_str().unwrap();
    assert!(
        text.starts_with(
            "The program is not ended and the profile wasn't saved: 4 boxes aren't finished"
        ),
        "{text}"
    );
    assert!(
        text.ends_with(
            "or give without_unfinished: true to save without them, or discard: true to end \
             without saving."
        ),
        "{text}"
    );
    assert_eq!(quits.load(Ordering::SeqCst), 0, "the program was not ended");
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing was saved");
    let got = api.dispatch(
        "program.exit",
        Some(&json!({"save": true, "without_unfinished": true})),
    );
    assert_eq!(got["result"]["exiting"], true, "{got}");
    assert_eq!(got["result"]["saved"], true, "{got}");
    let left_out = texts(&got["result"]["left_out"]);
    assert_eq!(quits.load(Ordering::SeqCst), 1);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(
        !saved.contains("aaaaaaaa-0000-4000-8000-000000000007"),
        "left out of the file"
    );
    let (again, _) = ops_profile("ctl-exit-unfinished-list");
    same_boxes_as_the_window(&again, &left_out);
    let _ = std::fs::remove_dir_all(dir);
}
