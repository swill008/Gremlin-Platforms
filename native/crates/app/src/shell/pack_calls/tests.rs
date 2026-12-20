// SPDX-License-Identifier: GPL-3.0-only

//! `device.export`, `device.import` and the pack undo scope over a fake rules port. Every test
//! fails on the old code: the calls were not registered (`unknown_call`) and `undo_import` did
//! not exist.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use gremlin_core::clock::{Clock, SystemClock};

use super::*;

#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<String>>,
    /// How many looks say "running" before the export ends.
    busy_looks: AtomicUsize,
    result: Mutex<Option<String>>,
    start_answer: Mutex<String>,
    import_answer: Mutex<String>,
    undo_answer: Mutex<String>,
    can_undo: AtomicBool,
    last_options: Mutex<String>,
    last_selection: Mutex<String>,
}

impl Fake {
    fn new() -> Arc<Self> {
        let f = Self::default();
        *f.start_answer.lock().unwrap() = r#"{"ok": true, "started": true}"#.into();
        *f.import_answer.lock().unwrap() = r#"{"ok": true, "report": "done"}"#.into();
        *f.undo_answer.lock().unwrap() = r#"{"ok": true, "report": "back"}"#.into();
        Arc::new(f)
    }

    fn note(&self, what: &str) {
        self.calls.lock().unwrap().push(what.to_owned());
    }

    fn did(&self, what: &str) -> bool {
        self.calls.lock().unwrap().iter().any(|c| c == what)
    }
}

impl PackPort for Fake {
    fn devices(&self) -> Result<String, String> {
        Ok(r#"{"ok": true, "devices": [
            {"name": "Test Stick", "guid": "G1", "label": "Test Stick", "hasFile": true, "canExport": true}
        ]}"#
        .into())
    }

    fn peek_device(&self, _: &str, _: &str) -> Result<String, String> {
        self.note("peek_device");
        Ok(
            r#"{"ok": true, "device": "Test Stick", "modes": [{"name": "Default", "count": 2}]}"#
                .into(),
        )
    }

    fn peek_size(&self, _: &str, _: &str, _: &str) -> Result<String, String> {
        self.note("peek_size");
        Ok(r#"{"ok": true, "bytes": 2048, "sizeText": "2 KB"}"#.into())
    }

    fn start_export(&self, _: &str, _: &str, options: &str) -> Result<String, String> {
        self.note("start_export");
        *self.last_options.lock().unwrap() = options.to_owned();
        Ok(self.start_answer.lock().unwrap().clone())
    }

    fn exporting(&self) -> bool {
        let left = self.busy_looks.load(Ordering::SeqCst);
        if left > 0 {
            self.busy_looks.store(left - 1, Ordering::SeqCst);
            return true;
        }
        false
    }

    fn take_result(&self) -> Option<String> {
        self.result.lock().unwrap().take()
    }

    fn preview_import(&self, _: &str, _: &str, selection: &str) -> Result<String, String> {
        self.note("preview_import");
        *self.last_selection.lock().unwrap() = selection.to_owned();
        Ok(r#"{"ok": true, "counts": {"bindings": 3}}"#.into())
    }

    fn drop_preview(&self) {
        self.note("drop_preview");
    }

    fn import(&self, _: &str, _: &str, selection: &str) -> Result<String, String> {
        self.note("import");
        *self.last_selection.lock().unwrap() = selection.to_owned();
        Ok(self.import_answer.lock().unwrap().clone())
    }

    fn can_undo(&self) -> bool {
        self.can_undo.load(Ordering::SeqCst)
    }

    fn undo_import(&self, force: bool) -> Result<String, String> {
        self.note(if force { "undo_force" } else { "undo" });
        Ok(self.undo_answer.lock().unwrap().clone())
    }
}

struct Rig {
    api: Arc<ControlApi>,
    fake: Arc<Fake>,
    running: Arc<AtomicBool>,
    window: Arc<AtomicBool>,
}

fn rig() -> Rig {
    let fake = Fake::new();
    let running = Arc::new(AtomicBool::new(false));
    let window = Arc::new(AtomicBool::new(false));
    let (r, w) = (Arc::clone(&running), Arc::clone(&window));
    let world = World {
        port: Arc::clone(&fake) as Arc<dyn PackPort>,
        running: Arc::new(move || r.load(Ordering::SeqCst)),
        window_open: Arc::new(move || w.load(Ordering::SeqCst)),
        hop: Arc::new(|_, job| Some(job())),
        look_every: Duration::from_millis(1),
        export_wait: Duration::from_millis(60),
    };
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register_over(&api, Arc::new(world));
    Rig {
        api,
        fake,
        running,
        window,
    }
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

#[cfg(windows)]
const DEST: &str = "C:\\Exports\\stick";
#[cfg(not(windows))]
const DEST: &str = "/exports/stick";
#[cfg(windows)]
const SRC: &str = "C:\\p\\x.gmap";
#[cfg(not(windows))]
const SRC: &str = "/p/x.gmap";
#[cfg(windows)]
const GONE: &str = "C:\\none.gmap";
#[cfg(not(windows))]
const GONE: &str = "/none.gmap";

#[test]
fn export_is_busy_while_the_export_window_is_open_and_starts_nothing() {
    let r = rig();
    r.window.store(true, Ordering::SeqCst);
    let a = r.api.dispatch(
        "device.export",
        Some(&json!({"device": "Test Stick", "path": DEST})),
    );
    assert_eq!(code(&a), "busy");
    assert!(!r.fake.did("start_export"));
    let status = r
        .api
        .dispatch("device.export", Some(&json!({"status": true})));
    assert_eq!(code(&status), "busy");
}

#[test]
fn export_peek_measures_and_writes_nothing() {
    let r = rig();
    let a = r.api.dispatch(
        "device.export",
        Some(&json!({"device": "test stick", "peek": true})),
    );
    let out = result(&a);
    assert_eq!(out["bytes"], json!(2048));
    assert_eq!(out["modes"][0]["name"], json!("Default"));
    assert!(!r.fake.did("start_export"));
}

#[test]
fn export_waits_for_the_file_and_answers_its_result_with_the_path() {
    let r = rig();
    r.fake.busy_looks.store(2, Ordering::SeqCst);
    *r.fake.result.lock().unwrap() = Some(r#"{"ok": true, "modes": ["Default"]}"#.into());
    let a = r.api.dispatch(
        "device.export",
        Some(
            &json!({"device": "Test Stick", "path": DEST, "modes": ["Default"], "overwrite": true}),
        ),
    );
    let out = result(&a);
    assert_eq!(out["device"], json!("Test Stick"));
    assert!(out["path"].as_str().unwrap().ends_with(".gmap"), "{out}");
    let options: Value = serde_json::from_str(&r.fake.last_options.lock().unwrap()).unwrap();
    assert_eq!(options["replace"], json!(true));
    assert_eq!(options["guid"], json!("G1"));
    assert_eq!(options["modes"], json!(["Default"]));
}

#[test]
fn export_still_running_after_the_wait_says_so_and_status_reads_the_result_later() {
    let r = rig();
    r.fake.busy_looks.store(1_000_000, Ordering::SeqCst);
    let a = r.api.dispatch(
        "device.export",
        Some(&json!({"device": "Test Stick", "path": DEST})),
    );
    assert_eq!(result(&a)["running"], json!(true));
    r.fake.busy_looks.store(0, Ordering::SeqCst);
    *r.fake.result.lock().unwrap() = Some(r#"{"ok": true}"#.into());
    let s = r
        .api
        .dispatch("device.export", Some(&json!({"status": true})));
    assert_eq!(result(&s)["running"], json!(false));
    assert_eq!(result(&s)["result"]["ok"], json!(true));
}

#[test]
fn export_refusals_map_to_codes() {
    let r = rig();
    let args = json!({"device": "Test Stick", "path": DEST});
    *r.fake.start_answer.lock().unwrap() =
        r#"{"ok": false, "busy": true, "error": "An export is still being written."}"#.into();
    assert_eq!(code(&r.api.dispatch("device.export", Some(&args))), "busy");
    *r.fake.start_answer.lock().unwrap() =
        r#"{"ok": false, "ask": true, "error": "Replace stick.gmap?"}"#.into();
    let ask = r.api.dispatch("device.export", Some(&args));
    assert_eq!(code(&ask), "refused");
    assert!(ask["error"].as_str().unwrap().contains("overwrite: true"));
    *r.fake.start_answer.lock().unwrap() =
        r#"{"ok": false, "error": "Save the file outside the module folder."}"#.into();
    assert_eq!(
        code(&r.api.dispatch("device.export", Some(&args))),
        "refused"
    );
    let unknown = r.api.dispatch(
        "device.export",
        Some(&json!({"device": "Nope", "path": DEST})),
    );
    assert_eq!(code(&unknown), "not_found");
    let relative = r.api.dispatch(
        "device.export",
        Some(&json!({"device": "Test Stick", "path": "x.gmap"})),
    );
    assert_eq!(code(&relative), "bad_args");
}

#[test]
fn export_over_an_existing_gmap_is_refused_unless_overwrite() {
    let dir = std::env::temp_dir().join(format!("pack_calls_s105_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("x.gmap");
    std::fs::write(&file, b"old").unwrap();
    let path = file.to_string_lossy().into_owned();
    let r = rig();
    *r.fake.start_answer.lock().unwrap() = r#"{"ok": true}"#.into();
    let a = r.api.dispatch(
        "device.export",
        Some(&json!({"device": "Test Stick", "path": path})),
    );
    assert_eq!(code(&a), "refused");
    let text = a["error"].as_str().unwrap();
    assert!(
        text.contains("x.gmap") && text.contains("overwrite: true"),
        "{text}"
    );
    assert!(!r.fake.did("start_export"));
    *r.fake.result.lock().unwrap() = Some(r#"{"ok": true}"#.into());
    let b = r.api.dispatch(
        "device.export",
        Some(&json!({"device": "Test Stick", "path": path, "overwrite": true})),
    );
    assert_eq!(b["ok"], json!(true), "{b}");
    assert!(r.fake.did("start_export"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_without_confirm_is_a_preview_and_changes_nothing() {
    let r = rig();
    let a = r.api.dispatch(
        "device.import",
        Some(&json!({"path": SRC, "device": "Test Stick", "target": "new"})),
    );
    assert_eq!(result(&a)["applied"], json!(false));
    assert_eq!(result(&a)["plan"]["counts"]["bindings"], json!(3));
    assert!(r.fake.did("preview_import") && r.fake.did("drop_preview"));
    assert!(!r.fake.did("import"));
    let sel: Value = serde_json::from_str(&r.fake.last_selection.lock().unwrap()).unwrap();
    assert_eq!(sel["target"], json!("new"));
}

#[test]
fn import_with_confirm_imports_and_says_how_to_undo() {
    let r = rig();
    let a = r.api.dispatch(
        "device.import",
        Some(&json!({"path": SRC, "device": "Test Stick", "target": "G1", "confirm": true})),
    );
    assert_eq!(result(&a)["applied"], json!(true));
    assert!(result(&a)["undo"].as_str().unwrap().contains("scope pack"));
    assert!(r.fake.did("import"));
    let sel: Value = serde_json::from_str(&r.fake.last_selection.lock().unwrap()).unwrap();
    assert_eq!(sel["targetGuid"], json!("G1"));
}

#[test]
fn import_is_not_ready_while_a_profile_runs_and_writes_nothing() {
    let r = rig();
    r.running.store(true, Ordering::SeqCst);
    let a = r.api.dispatch(
        "device.import",
        Some(&json!({"path": SRC, "confirm": true})),
    );
    assert_eq!(code(&a), "not_ready");
    assert!(!r.fake.did("import"));
    // The rules' own running refusal is not_ready too.
    r.running.store(false, Ordering::SeqCst);
    *r.fake.import_answer.lock().unwrap() =
        r#"{"ok": false, "error": "The profile is running."}"#.into();
    let b = r.api.dispatch(
        "device.import",
        Some(&json!({"path": SRC, "confirm": true})),
    );
    assert_eq!(code(&b), "not_ready");
}

#[test]
fn import_checks_the_selection_and_maps_a_missing_file_to_not_found() {
    let r = rig();
    let bad_items = r.api.dispatch(
        "device.import",
        Some(&json!({"path": SRC, "selection": {"items": "all"}})),
    );
    assert_eq!(code(&bad_items), "bad_args");
    assert!(!r.fake.did("preview_import"));
    *r.fake.import_answer.lock().unwrap() =
        r#"{"ok": false, "error": "The program couldn't find that file. Check the file name and try again."}"#.into();
    let gone = r.api.dispatch(
        "device.import",
        Some(&json!({"path": GONE, "confirm": true})),
    );
    assert_eq!(code(&gone), "not_found");
}

/// device.import reads a file by its full path only (S30): a relative one is `bad_args` and
/// the rules are never asked. Fails on the old code: any non-empty path went to the rules.
#[test]
fn import_needs_a_full_path() {
    let r = rig();
    for args in [
        json!({"path": "x.gmap"}),
        json!({"path": "x.gmap", "confirm": true}),
    ] {
        assert_eq!(
            code(&r.api.dispatch("device.import", Some(&args))),
            "bad_args"
        );
    }
    assert!(!r.fake.did("preview_import") && !r.fake.did("import"));
}

#[test]
fn undo_scope_pack_takes_the_import_back_or_asks_for_force() {
    let fake = Fake::new();
    assert_eq!(
        undo_over(&*fake, false, false).unwrap_err().code,
        Code::Refused
    );
    fake.can_undo.store(true, Ordering::SeqCst);
    assert_eq!(
        undo_over(&*fake, true, false).unwrap_err().code,
        Code::NotReady
    );
    let done = undo_over(&*fake, false, false).unwrap();
    assert_eq!(done["scope"], json!("pack"));
    assert!(done["text"].as_str().unwrap().contains("back"));
    *fake.undo_answer.lock().unwrap() =
        r#"{"ok": false, "ask": true, "changed": ["setup"]}"#.into();
    let asked = undo_over(&*fake, false, false).unwrap_err();
    assert_eq!(asked.code, Code::Refused);
    assert!(asked.text.contains("force: true"));
    assert!(undo_over(&*fake, false, true).is_err() && fake.did("undo_force"));
}
