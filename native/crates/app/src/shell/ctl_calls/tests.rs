// SPDX-License-Identifier: GPL-3.0-only

//! The control API's option, trace, log, dialog and tray calls against Python's answers
//! (`test/golden_files/make_ctl_option_answers.py`) and its rules.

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
            test_mode: true,
            options: Some(window),
            devices,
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
    // option.get: "<exception class>: <text>", code failed (Python: type(error).__name__).
    failing.value.store(true, Ordering::SeqCst);
    let got = api.dispatch("option.get", Some(&json!({"key": "global/general/debug"})));
    assert_eq!(got["error"], json!("GremlinError: the file is damaged"));
    assert_eq!(got["code"], json!("failed"));
    failing.value.store(false, Ordering::SeqCst);
    // option.set: the owner's own error, not "The setting was not changed.".
    failing.set.store(true, Ordering::SeqCst);
    let set = json!({"key": "global/general/debug", "value": "more"});
    let got = api.dispatch("option.set", Some(&set));
    assert_eq!(got["error"], json!("PluginError: cannot write"));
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
    // A tiny file cap: the file is full after the first line, the call still has them all.
    let mut log = super::super::qt_log::QtLog::open(
        &dir,
        10,
        super::super::qt_log::MAX_BYTES,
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
