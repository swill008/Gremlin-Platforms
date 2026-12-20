// SPDX-License-Identifier: GPL-3.0-only

//! The information calls over fake ports. Every test fails on the old code: no such call was
//! registered, so each answers `unknown_call`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, PropertyType, Value as Setting};
use gremlin_core::search_query::NoLabels;

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-info-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(dir: &std::path::Path) -> Arc<Config> {
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    ));
    config
        .register(
            "global",
            "general",
            "shown",
            PropertyType::Bool,
            Setting::Bool(true),
            "Shown.",
            Map::new(),
            true,
        )
        .unwrap();
    config
        .register(
            "global",
            "general",
            "hidden",
            PropertyType::Int,
            Setting::Int(7),
            "Hidden.",
            json!({"min": 0, "max": 100})
                .as_object()
                .cloned()
                .unwrap_or_default(),
            false,
        )
        .unwrap();
    config
}

fn api_of(parts: Parts) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(&api, parts);
    api
}

fn parts(tag: &str, test_mode: bool) -> Parts {
    Parts::new(config(&temp_dir(tag)), test_mode)
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

// --- health ------------------------------------------------------------------------------------

struct FakeHealth(Result<(), CallError>);

impl HealthPort for FakeHealth {
    fn rows(&self) -> Result<Vec<HealthRow>, CallError> {
        self.0.clone().map(|()| {
            vec![
                HealthRow {
                    binding: json!({"input": "Button 1"}),
                    checks: vec![HealthCheck {
                        check: "notFound".into(),
                        why: "vJoy 3 Button 5 is not set up".into(),
                    }],
                },
                HealthRow {
                    binding: json!({"input": "Button 2"}),
                    checks: vec![HealthCheck {
                        check: "noBindings".into(),
                        why: String::new(),
                    }],
                },
            ]
        })
    }

    fn notices(&self) -> Vec<Value> {
        vec![json!({"id": 1, "plugin": "elite", "level": "warning", "text": "A stick is missing"})]
    }
}

#[test]
fn health_list_has_findings_and_plugin_notices_as_their_own_part() {
    let mut p = parts("health", false);
    p.health = Some(Arc::new(FakeHealth(Ok(()))));
    let api = api_of(p);
    let all = api.dispatch("health.list", None);
    let r = result(&all);
    assert_eq!(r["count"], json!(2));
    assert_eq!(r["by_check"]["notFound"], json!(1));
    assert_eq!(
        r["rows"][0]["checks"][0]["label"],
        json!("Binding output not found")
    );
    assert_eq!(r["plugins"][0]["text"], json!("A stick is missing"));
    let one = api.dispatch("health.list", Some(&json!({"check": "notFound"})));
    assert_eq!(result(&one)["count"], json!(1));
}

#[test]
fn health_list_is_not_ready_while_search_reads_never_an_empty_list() {
    let mut p = parts("health-wait", false);
    p.health = Some(Arc::new(FakeHealth(Err(CallError::new(
        "Search is still reading.",
        Code::NotReady,
    )))));
    let api = api_of(p);
    assert_eq!(code(&api.dispatch("health.list", None)), "not_ready");
}

// --- history -----------------------------------------------------------------------------------

struct FakeHistory {
    entries: Vec<Entry>,
    restored: Mutex<Vec<String>>,
    ask: bool,
}

fn entry(id: &str, at: f64, area: &str, kind: &str, extra: Value) -> Entry {
    let mut e = Entry::new();
    e.insert("id".into(), json!(id));
    e.insert("at".into(), json!(at));
    e.insert("area".into(), json!(area));
    e.insert("kind".into(), json!(kind));
    e.insert("title".into(), json!(format!("Entry {id}")));
    if let Some(extra) = extra.as_object() {
        for (k, v) in extra {
            e.insert(k.clone(), v.clone());
        }
    }
    e
}

impl HistoryPort for FakeHistory {
    fn entries(&self, area: Option<&str>) -> Vec<Entry> {
        self.entries
            .iter()
            .filter(|e| area.is_none_or(|a| e["area"] == json!(a)))
            .cloned()
            .collect()
    }

    fn entry(&self, id: &str) -> Option<Entry> {
        self.entries.iter().find(|e| e["id"] == json!(id)).cloned()
    }

    fn describe(&self, _entry: &Entry) -> EntryFacts {
        EntryFacts {
            when: "19:47".into(),
            can_restore_before: true,
            can_restore_after: false,
            danger: false,
        }
    }

    fn restore(&self, id: &str, which: &str, _outside_ok: bool) -> RestoreResult {
        self.restored.lock().unwrap().push(format!("{id}:{which}"));
        RestoreResult {
            ok: !self.ask,
            message: "Restored.".into(),
            ask: self.ask,
        }
    }
}

struct FakeState {
    unsaved: AtomicBool,
    running: AtomicBool,
    /// The main window isn't up yet.
    down: AtomicBool,
}

impl EditState for FakeState {
    fn unsaved(&self) -> bool {
        self.unsaved.load(Ordering::SeqCst)
    }
    fn run_active(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    fn window_up(&self) -> bool {
        !self.down.load(Ordering::SeqCst)
    }
}

fn history_parts(tag: &str, ask: bool) -> (Parts, Arc<FakeHistory>, Arc<FakeState>) {
    let history = Arc::new(FakeHistory {
        entries: vec![
            entry("a", 300.0, "profile", "input", json!({})),
            entry(
                "b",
                200.0,
                "settings",
                "settings",
                json!({"before": {"global/control/allow-other-programs": false}}),
            ),
            entry("c", 100.0, "modules", "module", json!({})),
        ],
        restored: Mutex::new(Vec::new()),
        ask,
    });
    let state = Arc::new(FakeState {
        unsaved: AtomicBool::new(false),
        running: AtomicBool::new(false),
        down: AtomicBool::new(false),
    });
    let mut p = parts(tag, false);
    p.history = Some(history.clone());
    p.state = Some(state.clone());
    (p, history, state)
}

#[test]
fn history_list_pages_and_filters() {
    let (p, _, _) = history_parts("hist-list", false);
    let api = api_of(p);
    let r = api.dispatch("history.list", Some(&json!({"limit": 2})));
    assert_eq!(result(&r)["count"], json!(3));
    assert_eq!(result(&r)["entries"].as_array().unwrap().len(), 2);
    assert_eq!(result(&r)["entries"][0]["id"], json!("a"));
    let area = api.dispatch("history.list", Some(&json!({"area": "modules"})));
    assert_eq!(result(&area)["entries"][0]["id"], json!("c"));
    let since = api.dispatch("history.list", Some(&json!({"since": 250})));
    assert_eq!(result(&since)["count"], json!(1));
}

#[test]
fn history_restore_refuses_an_entry_that_touches_the_control_switch() {
    let (p, history, _) = history_parts("hist-switch", false);
    let api = api_of(p);
    let r = api.dispatch("history.restore", Some(&json!({"id": "b"})));
    assert_eq!(code(&r), "refused");
    assert!(
        history.restored.lock().unwrap().is_empty(),
        "nothing was put back"
    );
}

/// Until the main window is up a restore is `not_ready` and puts nothing back (the old code
/// restored whatever the program had).
#[test]
fn history_restore_waits_for_the_main_window() {
    let (p, history, state) = history_parts("hist-window", false);
    let api = api_of(p);
    state.down.store(true, Ordering::SeqCst);
    assert_eq!(
        code(&api.dispatch(
            "history.restore",
            Some(&json!({"id": "a", "discard": true}))
        )),
        "not_ready"
    );
    assert!(history.restored.lock().unwrap().is_empty());
    state.down.store(false, Ordering::SeqCst);
    let ok = api.dispatch(
        "history.restore",
        Some(&json!({"id": "a", "discard": true})),
    );
    assert_eq!(result(&ok)["ok"], json!(true));
}

#[test]
fn history_restore_into_the_open_profile_waits_for_discard_when_unsaved() {
    let (p, history, state) = history_parts("hist-unsaved", false);
    let api = api_of(p);
    state.unsaved.store(true, Ordering::SeqCst);
    assert_eq!(
        code(&api.dispatch("history.restore", Some(&json!({"id": "a"})))),
        "not_ready"
    );
    assert!(history.restored.lock().unwrap().is_empty());
    let ok = api.dispatch(
        "history.restore",
        Some(&json!({"id": "a", "which": "after", "discard": true})),
    );
    assert_eq!(result(&ok)["ok"], json!(true));
    assert_eq!(history.restored.lock().unwrap().as_slice(), ["a:after"]);
    state.running.store(true, Ordering::SeqCst);
    assert_eq!(
        code(&api.dispatch(
            "history.restore",
            Some(&json!({"id": "a", "discard": true}))
        )),
        "not_ready"
    );
}

#[test]
fn history_restore_unknown_entry_and_outside_question() {
    let (p, _, _) = history_parts("hist-unknown", true);
    let api = api_of(p);
    assert_eq!(
        code(&api.dispatch("history.restore", Some(&json!({"id": "zzz"})))),
        "not_found"
    );
    // The owner asks about a folder: the answer is a refusal that names `outside_ok`.
    let asked = api.dispatch("history.restore", Some(&json!({"id": "c"})));
    assert_eq!(code(&asked), "refused");
    assert!(asked["error"].as_str().unwrap().contains("outside_ok"));
}

// --- search ------------------------------------------------------------------------------------

struct FakeSearch;

impl SearchPort for FakeSearch {
    fn snapshot(&self) -> Option<SearchSnapshot> {
        let row = |source: &str, path: &str, text: &str| {
            Arc::new(WindowRow {
                source: source.into(),
                source_path: path.into(),
                text: text.into(),
                ..WindowRow::default()
            })
        };
        Some(SearchSnapshot {
            rows: vec![
                row("open", "p.xml", "Map to vJoy 1 Button 1"),
                row("profile", "p.xml", "Map to vJoy 1 Button 1"),
                row("profile", "q.xml", "Hello"),
            ],
            status: IndexStatus {
                state: "ready".into(),
                done: 3,
                total: 3,
                unreadable: Vec::new(),
            },
            labels: Box::new(NoLabels),
        })
    }
}

#[test]
fn search_query_matches_rows_and_the_open_profile_stands_for_its_file() {
    let mut p = parts("search", false);
    p.search = Some(Arc::new(FakeSearch));
    let api = api_of(p);
    let r = api.dispatch("search.query", Some(&json!({"query": "vjoy"})));
    assert_eq!(
        result(&r)["count"],
        json!(1),
        "the saved copy of the open file is left out: {r}"
    );
    assert_eq!(result(&r)["rows"][0]["source"], json!("open"));
    assert_eq!(result(&r)["status"], json!("ready"));
    let profile = api.dispatch(
        "search.query",
        Some(&json!({"query": "vjoy", "source": "profile"})),
    );
    assert_eq!(result(&profile)["count"], json!(1));
    let bad = api.dispatch("search.query", Some(&json!({"query": "(", "regex": true})));
    assert_eq!(code(&bad), "bad_args");
}

// --- library -----------------------------------------------------------------------------------

struct FakeLibrary {
    calls: Mutex<Vec<String>>,
    edited: bool,
}

impl LibraryPort for FakeLibrary {
    fn call(&self, method: &str, _args: Vec<Value>) -> Result<Value, String> {
        self.calls.lock().unwrap().push(method.to_owned());
        Ok(match method {
            "devices" => json!([{
                "key": "d1", "name": "Stick", "description": "", "active": "s1",
                "setups": [
                    {"key": "s1", "name": "Flight", "title": "Flight", "origin": "saved", "own": true, "madeBy": "user", "description": "x"},
                    {"key": "s2", "name": "Drive", "title": "Drive", "origin": "saved", "own": true, "madeBy": "user", "description": ""}
                ]
            }]),
            "settings" => json!({"keep": 5, "default_parts": [], "folder": "C:/lib"}),
            "size_bytes" => json!(1234),
            "plan_active" => {
                json!({"ok": true, "edited": if self.edited { json!({"setup": "s1"}) } else { Value::Null }})
            }
            "make_active" => json!({"ok": true, "changed": ["p.xml"]}),
            _ => json!({"ok": true}),
        })
    }
}

#[test]
fn library_list_has_the_records_with_their_configurations_and_the_active_one() {
    let mut p = parts("lib-list", false);
    p.library = Some(Arc::new(FakeLibrary {
        calls: Mutex::new(Vec::new()),
        edited: false,
    }));
    let api = api_of(p);
    let r = api.dispatch("library.list", None);
    let device = &result(&r)["devices"][0];
    assert_eq!(device["setups"][0]["active"], json!(true));
    assert_eq!(device["setups"][1]["active"], json!(false));
    assert_eq!(device["setups"][0]["origin"], json!("saved"));
    assert_eq!(device["setups"][0]["madeBy"], json!("user"));
    assert_eq!(result(&r)["bytes"], json!(1234));
}

#[test]
fn library_apply_needs_confirm_and_a_choice_about_edits() {
    let mut p = parts("lib-apply", false);
    let lib = Arc::new(FakeLibrary {
        calls: Mutex::new(Vec::new()),
        edited: true,
    });
    p.library = Some(lib.clone());
    let api = api_of(p);
    let no = api.dispatch(
        "library.apply",
        Some(&json!({"key": "s2", "confirm": false})),
    );
    assert_eq!(code(&no), "refused");
    assert!(!lib.calls.lock().unwrap().iter().any(|c| c == "make_active"));
    let edits = api.dispatch(
        "library.apply",
        Some(&json!({"key": "s2", "confirm": true})),
    );
    assert_eq!(code(&edits), "bad_args");
    let done = api.dispatch(
        "library.apply",
        Some(&json!({"key": "s2", "confirm": true, "edits": "new"})),
    );
    assert_eq!(result(&done)["changed"][0], json!("p.xml"));
    assert_eq!(
        lib.calls.lock().unwrap().as_slice(),
        ["plan_active", "plan_active", "make_active"]
    );
}

// --- modules, settings, drivers ------------------------------------------------------------------

#[test]
fn modules_get_reads_the_module_files() {
    let dir = temp_dir("modules");
    let stick = dir.join("Test Stick");
    std::fs::create_dir_all(&stick).unwrap();
    std::fs::write(
        stick.join("module.json"),
        r#"{"device": "Test Stick", "claim": {"axes": [1, 2], "buttons": [1, 2, 3], "hats": [1]}}"#,
    )
    .unwrap();
    let mut p = parts("modules-cfg", false);
    p.modules_dir = Some(dir);
    let api = api_of(p);
    let r = api.dispatch("modules.get", Some(&json!({"device": "test stick"})));
    let module = &result(&r)["modules"][0];
    assert_eq!(module["claims"]["axes"], json!([1, 2]));
    assert_eq!(module["claims"]["buttons"], json!([1, 2, 3]));
    assert_eq!(module["kind"], json!("input"));
    assert_eq!(
        code(&api.dispatch("modules.get", Some(&json!({"device": "nope"})))),
        "not_found"
    );
}

/// `modules.get` takes a device id in any form (braces, dashes or none, any case), as
/// `claims.list` does. On the old code only the stored spelling matched: `not_found`.
#[test]
fn modules_get_takes_a_guid_in_any_form() {
    let dir = temp_dir("modules-guid");
    let stick = dir.join("Test Stick");
    std::fs::create_dir_all(&stick).unwrap();
    std::fs::write(
        stick.join("module.json"),
        r#"{"device": "Test Stick", "boundGuidLocal": "{ABCDEF01-2345-6789-ABCD-EF0123456789}"}"#,
    )
    .unwrap();
    let mut p = parts("modules-guid-cfg", false);
    p.modules_dir = Some(dir);
    let api = api_of(p);
    for form in [
        "{ABCDEF01-2345-6789-ABCD-EF0123456789}",
        "abcdef01-2345-6789-abcd-ef0123456789",
        "abcdef0123456789abcdef0123456789",
    ] {
        let r = api.dispatch("modules.get", Some(&json!({"device": form})));
        assert_eq!(
            result(&r)["modules"][0]["name"],
            json!("Test Stick"),
            "{form}"
        );
    }
}

/// Control API batch 2: `modules.get` also gives the file's path and last write, and lists a
/// module file that can't be read apart (`read_modules` leaves it out). On the old code there
/// were no `path`, `modified` or `damaged` fields and a damaged folder was `not_found`.
#[test]
fn modules_get_gives_the_path_the_stamp_and_lists_a_damaged_file_apart() {
    let dir = temp_dir("modules-damaged");
    let stick = dir.join("Test Stick");
    std::fs::create_dir_all(&stick).unwrap();
    std::fs::write(stick.join("module.json"), r#"{"device": "Test Stick"}"#).unwrap();
    let broken = dir.join("Broken Stick");
    std::fs::create_dir_all(&broken).unwrap();
    std::fs::write(broken.join("module.json"), "{not json").unwrap();
    let mut p = parts("modules-damaged-cfg", false);
    p.modules_dir = Some(dir);
    let api = api_of(p);
    let all = api.dispatch("modules.get", None);
    let modules = result(&all)["modules"].as_array().unwrap().clone();
    assert_eq!(modules.len(), 1, "{all}");
    assert!(modules[0]["path"]
        .as_str()
        .unwrap()
        .ends_with("module.json"));
    assert!(modules[0]["modified"].as_f64().unwrap() > 0.0);
    let damaged = result(&all)["damaged"].as_array().unwrap().clone();
    assert_eq!(damaged.len(), 1, "{all}");
    assert_eq!(damaged[0]["slug"], json!("Broken Stick"));
    assert!(!damaged[0]["damaged"].as_str().unwrap().is_empty());
    let one = api.dispatch("modules.get", Some(&json!({"device": "broken stick"})));
    assert_eq!(result(&one)["modules"], json!([]), "{one}");
    assert_eq!(result(&one)["damaged"].as_array().unwrap().len(), 1);
}

#[test]
fn settings_get_reads_exposed_and_hidden_settings_and_flush_answers() {
    let api = api_of(parts("settings", false));
    let shown = api.dispatch(
        "settings.get",
        Some(&json!({"key": "global/general/shown"})),
    );
    assert_eq!(result(&shown)["value"], json!(true));
    assert_eq!(result(&shown)["exposed"], json!(true));
    let hidden = api.dispatch(
        "settings.get",
        Some(&json!({"key": "global/general/hidden"})),
    );
    assert_eq!(result(&hidden)["value"], json!(7));
    assert_eq!(result(&hidden)["exposed"], json!(false));
    assert_eq!(
        code(&api.dispatch("settings.get", Some(&json!({"key": "global/general/none"})))),
        "not_found"
    );
    let listed = api.dispatch("settings.get", Some(&json!({"prefix": "global/general"})));
    assert_eq!(
        result(&listed)["settings"].as_array().unwrap().len(),
        1,
        "only the exposed one is listed"
    );
    assert_eq!(
        result(&api.dispatch("settings.flush", None))["flushed"],
        json!(true)
    );
}

struct FakeDrivers;

impl DriversPort for FakeDrivers {
    fn versions(&self) -> Result<Vec<(String, String)>, String> {
        Ok(vec![
            ("vjoy".into(), "2.2.2.0".into()),
            ("hidhide".into(), String::new()),
        ])
    }
    fn vjoy_devices(&self) -> Result<Vec<VJoyDevice>, String> {
        Ok(vec![VJoyDevice::new(
            1,
            &["x".to_owned(), "y".to_owned()],
            32,
            1,
        )])
    }
}

#[test]
fn drivers_status_lists_the_three_drivers_read_only() {
    let mut p = parts("drivers", false);
    p.drivers = Some(Arc::new(FakeDrivers));
    let api = api_of(p);
    let r = api.dispatch("drivers.status", None);
    let drivers = result(&r)["drivers"].as_array().unwrap();
    assert_eq!(drivers.len(), 3);
    assert_eq!(drivers[0]["key"], json!("vjoy"));
    assert_eq!(drivers[0]["installed"], json!(true));
    assert_eq!(drivers[0]["devices"][0]["id"], json!(1));
    assert_eq!(drivers[2]["installed"], json!(false));
    assert_eq!(drivers[2]["state"], json!("missing"));
}

// --- osc ---------------------------------------------------------------------------------------

struct FakeOsc {
    sent: Mutex<Vec<OscRequest>>,
}

impl OscPort for FakeOsc {
    fn recent(&self) -> Vec<OscEntry> {
        let one = |seq: u64, direction: &'static str| OscEntry {
            seq,
            time: 1.0,
            direction,
            address: "/x".into(),
            args: vec![json!(["f", "0.5"])],
            peer: String::new(),
            matched: Vec::new(),
        };
        vec![one(1, "in"), one(2, "out"), one(3, "in")]
    }
    fn listening(&self) -> bool {
        true
    }
    fn send(&self, request: OscRequest) -> Result<(), String> {
        if request.target == "none" {
            return Err("no such target".into());
        }
        self.sent.lock().unwrap().push(request);
        Ok(())
    }
}

#[test]
fn osc_recent_has_markers_and_osc_send_exists_in_test_mode_only() {
    let osc = Arc::new(FakeOsc {
        sent: Mutex::new(Vec::new()),
    });
    let mut normal = parts("osc-normal", false);
    normal.osc = Some(osc.clone());
    let api = api_of(normal);
    let r = api.dispatch("osc.recent", Some(&json!({"after": 1})));
    assert_eq!(result(&r)["entries"].as_array().unwrap().len(), 2);
    assert_eq!(result(&r)["next"], json!(3));
    assert_eq!(result(&r)["listening"], json!(true));
    let outs = api.dispatch("osc.recent", Some(&json!({"direction": "out"})));
    assert_eq!(result(&outs)["entries"].as_array().unwrap().len(), 1);
    let send = api.dispatch("osc.send", Some(&json!({"target": "t", "address": "/x"})));
    assert_eq!(code(&send), "unknown_call");

    let mut test = parts("osc-test", true);
    test.osc = Some(osc.clone());
    let api = api_of(test);
    let sent = api.dispatch(
        "osc.send",
        Some(&json!({"target": "t", "address": "/x", "args": [{"value": 0.5, "type": "float"}, {"value": true}]})),
    );
    assert_eq!(result(&sent)["sent"], json!(true));
    let got = osc.sent.lock().unwrap();
    assert_eq!(got[0].args.len(), 2);
    assert_eq!(got[0].source, "API");
    drop(got);
    assert_eq!(
        code(&api.dispatch(
            "osc.send",
            Some(&json!({"target": "none", "address": "/x"}))
        )),
        "refused"
    );
    assert_eq!(
        code(&api.dispatch("osc.send", Some(&json!({"target": "t", "address": "x"})))),
        "bad_args"
    );
}
