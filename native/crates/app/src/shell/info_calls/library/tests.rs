// SPDX-License-Identifier: GPL-3.0-only

//! `library.save`, `library.copy` and `library.swap` over a fake Library port. Every test
//! fails on the old code: the calls were not registered, so each answers `unknown_call`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::Config;
use gremlin_core::control::ControlApi;
use serde_json::{json, Value};

use super::super::{register, EditState, LibraryPort, Parts};

struct FakeLibrary {
    calls: Mutex<Vec<(String, Vec<Value>)>>,
    /// Which setup the device has as its active one now.
    active: Mutex<String>,
    open_path: Value,
}

impl FakeLibrary {
    fn new(open_path: Value) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            active: Mutex::new("s1".into()),
            open_path,
        })
    }

    fn names(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .map(|c| c.0.clone())
            .collect()
    }

    fn args_of(&self, method: &str) -> Vec<Value> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|c| c.0 == method)
            .map(|c| c.1.clone())
            .unwrap_or_default()
    }
}

impl LibraryPort for FakeLibrary {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, String> {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_owned(), args.clone()));
        Ok(match method {
            "devices" => json!([
                {"key": "d1", "name": "Shown Stick", "ownName": "Stick", "guid": "G1",
                 "active": *self.active.lock().unwrap(), "setups": []},
                {"key": "d2", "name": "Pedals", "ownName": "", "guid": "G2", "active": "", "setups": []}
            ]),
            "open_profile_row" => self.open_path.clone(),
            "save_configuration" => {
                *self.active.lock().unwrap() = "s9".into();
                let title = args[3]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(40)
                    .collect::<String>();
                json!({"ok": true, "device": "d1", "warnings": [],
                       "setup": {"key": "s9", "name": title, "title": title}})
            }
            "keep" => json!({"ok": true}),
            "plan_copy" => json!({"ok": true, "target": "Stick", "items": ["setup"], "modes": []}),
            "copy" => json!({"ok": true, "autosaves": ["a1"], "changed": ["p.xml"], "failed": []}),
            "plan_swap" => json!({"ok": true, "items": ["setup"]}),
            "swap" => json!({"ok": true, "autosaves": ["a2"], "label": "Swapped"}),
            _ => json!({"ok": true}),
        })
    }
}

struct State(AtomicBool);

impl EditState for State {
    fn unsaved(&self) -> bool {
        false
    }

    fn run_active(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    fn window_up(&self) -> bool {
        true
    }
}

fn api_of(lib: &Arc<FakeLibrary>, running: bool) -> Arc<ControlApi> {
    let dir = std::env::temp_dir().join(format!("gremlin-libcalls-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    ));
    let mut p = Parts::new(config, false);
    p.library = Some(Arc::clone(lib) as Arc<dyn LibraryPort>);
    p.state = Some(Arc::new(State(AtomicBool::new(running))));
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(&api, p);
    api
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

#[test]
fn save_uses_the_devices_own_name_and_the_open_profiles_bindings() {
    let lib = FakeLibrary::new(json!({"path": "C:/p/open.xml"}));
    let api = api_of(&lib, false);
    let r = api.dispatch(
        "library.save",
        Some(&json!({"device": "d1", "name": "Flight", "description": "x"})),
    );
    let out = result(&r);
    assert_eq!(out["key"], json!("s9"));
    assert_eq!(out["active"], json!(true));
    assert_eq!(out["profile"], json!("open"));
    assert_eq!(
        lib.args_of("save_configuration"),
        vec![
            json!("Stick"),
            json!("G1"),
            json!("C:/p/open.xml"),
            json!("Flight"),
            json!("x")
        ]
    );
}

#[test]
fn save_of_a_never_saved_profile_passes_dot_and_none_passes_nothing() {
    let lib = FakeLibrary::new(json!({"path": ""}));
    let api = api_of(&lib, false);
    api.dispatch("library.save", Some(&json!({"device": "d2"})));
    assert_eq!(lib.args_of("save_configuration")[2], json!("."));
    api.dispatch(
        "library.save",
        Some(&json!({"device": "d2", "profile": "none"})),
    );
    assert_eq!(lib.args_of("save_configuration")[2], json!(""));
}

#[test]
fn save_checks_the_device_and_the_profile_file_and_reports_a_cut_name() {
    let lib = FakeLibrary::new(json!(null));
    let api = api_of(&lib, false);
    assert_eq!(
        code(&api.dispatch("library.save", Some(&json!({"device": "nope"})))),
        "not_found"
    );
    assert_eq!(
        code(&api.dispatch("library.save", Some(&json!({})))),
        "bad_args"
    );
    let missing = api.dispatch(
        "library.save",
        Some(&json!({"device": "d1", "profile": "C:/does/not/exist.xml"})),
    );
    assert_eq!(code(&missing), "not_found");
    assert!(!lib.names().contains(&"save_configuration".to_owned()));
    let long = "n".repeat(60);
    let r = api.dispatch("library.save", Some(&json!({"device": "d1", "name": long})));
    assert_eq!(result(&r)["name_cut"], json!(true));
}

/// A path that isn't a saved profile (a text file, a folder, an .xml that isn't a profile) is
/// refused by save, copy and swap before anything is called. On the old code save took any
/// existing file and copy/swap took any text.
#[test]
fn only_real_profile_files_are_taken() {
    let dir = std::env::temp_dir().join(format!("gremlin-libprof-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let text = dir.join("notes.txt");
    std::fs::write(&text, "<profile/>").unwrap();
    let other = dir.join("other.xml");
    std::fs::write(&other, "<settings/>").unwrap();
    let real = dir.join("real.xml");
    std::fs::write(&real, "<?xml version=\"1.0\"?>\n<profile version=\"1\"/>").unwrap();
    let lib = FakeLibrary::new(json!(null));
    let api = api_of(&lib, false);
    for bad in [&text, &other, &dir] {
        let path = bad.to_string_lossy().into_owned();
        let save = api.dispatch(
            "library.save",
            Some(&json!({"device": "d1", "profile": path})),
        );
        assert!(["refused", "not_found"].contains(&code(&save)), "{path}");
        let copy = api.dispatch(
            "library.copy",
            Some(&json!({"source": "s1", "target": "d2", "confirm": true, "profiles": [path]})),
        );
        assert!(["refused", "not_found"].contains(&code(&copy)), "{path}");
        let swap = api.dispatch(
            "library.swap",
            Some(&json!({"first": "d1", "second": "d2", "confirm": true, "profiles": [path]})),
        );
        assert!(["refused", "not_found"].contains(&code(&swap)), "{path}");
    }
    let names = lib.names();
    for call in ["save_configuration", "copy", "swap"] {
        assert!(!names.contains(&call.to_owned()), "{call} ran");
    }
    let ok = api.dispatch(
        "library.copy",
        Some(&json!({"source": "s1", "target": "d2", "confirm": true,
                     "profiles": [real.to_string_lossy()]})),
    );
    assert_eq!(result(&ok)["applied"], json!(true), "{ok}");
}

#[test]
fn save_may_run_while_a_profile_runs_and_keep_keeps_an_autosave() {
    let lib = FakeLibrary::new(json!(null));
    let api = api_of(&lib, true);
    assert_eq!(
        result(&api.dispatch("library.save", Some(&json!({"device": "d1"}))))["ok"],
        json!(true)
    );
    let kept = api.dispatch(
        "library.save",
        Some(&json!({"keep": true, "key": "auto1", "name": "Mine"})),
    );
    assert_eq!(result(&kept)["kept"], json!(true));
    assert_eq!(
        lib.args_of("keep"),
        vec![json!("auto1"), json!("Mine"), json!("")]
    );
}

#[test]
fn copy_without_confirm_is_the_plan_only_and_changes_nothing() {
    let lib = FakeLibrary::new(json!(null));
    let api = api_of(&lib, false);
    let r = api.dispatch(
        "library.copy",
        Some(&json!({"source": "s1", "target": "d2"})),
    );
    assert_eq!(result(&r)["applied"], json!(false));
    assert_eq!(result(&r)["plan"]["target"], json!("Stick"));
    assert!(!lib.names().contains(&"copy".to_owned()));
    // preview: true wins over confirm.
    let both = api.dispatch(
        "library.copy",
        Some(&json!({"source": "s1", "target": "d2", "confirm": true, "preview": true})),
    );
    assert_eq!(result(&both)["applied"], json!(false));
    assert!(!lib.names().contains(&"copy".to_owned()));
}

#[test]
fn copy_with_confirm_copies_all_parts_to_the_target_stick() {
    let lib = FakeLibrary::new(json!(null));
    let api = api_of(&lib, false);
    let r = api.dispatch(
        "library.copy",
        Some(&json!({"source": "s1", "target": "d2", "confirm": true})),
    );
    assert_eq!(result(&r)["applied"], json!(true));
    assert_eq!(result(&r)["changed"][0], json!("p.xml"));
    let sent = lib.args_of("copy");
    assert_eq!(sent[0], json!("s1"));
    assert_eq!(sent[1], json!("Pedals"));
    assert_eq!(sent[2], json!("G2"));
    assert_eq!(sent[3].as_array().unwrap().len(), 5);
}

#[test]
fn copy_and_swap_are_refused_while_a_profile_runs_and_write_nothing() {
    let lib = FakeLibrary::new(json!(null));
    let api = api_of(&lib, true);
    let copy = api.dispatch(
        "library.copy",
        Some(&json!({"source": "s1", "target": "d2", "confirm": true})),
    );
    assert_eq!(code(&copy), "not_ready");
    let swap = api.dispatch(
        "library.swap",
        Some(&json!({"first": "d1", "second": "d2", "confirm": true})),
    );
    assert_eq!(code(&swap), "not_ready");
    let names = lib.names();
    assert!(!names.contains(&"copy".to_owned()) && !names.contains(&"swap".to_owned()));
    // A preview is still fine.
    let plan = api.dispatch(
        "library.swap",
        Some(&json!({"first": "d1", "second": "d2"})),
    );
    assert_eq!(result(&plan)["applied"], json!(false));
}

#[test]
fn swap_previews_then_swaps_and_checks_its_arguments() {
    let lib = FakeLibrary::new(json!(null));
    let api = api_of(&lib, false);
    let r = api.dispatch(
        "library.swap",
        Some(&json!({"first": "d1", "second": "d2", "confirm": true, "parts": ["setup"]})),
    );
    assert_eq!(result(&r)["label"], json!("Swapped"));
    assert_eq!(
        lib.args_of("swap"),
        vec![
            json!(["Stick", "G1"]),
            json!(["Pedals", "G2"]),
            json!(["setup"]),
            json!([])
        ]
    );
    let same = api.dispatch(
        "library.swap",
        Some(&json!({"first": "d1", "second": "d1"})),
    );
    assert_eq!(code(&same), "bad_args");
    let bad = api.dispatch(
        "library.swap",
        Some(&json!({"first": "d1", "second": "d2", "parts": ["colour"]})),
    );
    assert_eq!(code(&bad), "bad_args");
}
