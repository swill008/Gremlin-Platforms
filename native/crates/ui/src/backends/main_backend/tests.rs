// SPDX-License-Identifier: GPL-3.0-only

//! The Rust link against the old program's own behaviour
//! (`test/golden_files/main_backend_expected.json`, saved answers, kept by hand from
//! the old program's backend), plus races of the link's calls.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::config::{PropertyType, Value as ConfigValue};
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use super::*;
use crate::backends::test_support::FakeConfig;
use crate::main_window::backend::{InputCommand, JsResult, SaveIssue};

fn golden() -> Value {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/main_backend_expected.json"
    ))
    .expect("golden file");
    serde_json::from_str(&text).expect("golden JSON")
}

type Log = Arc<Mutex<Vec<String>>>;

struct Hub(Log);

impl NoticeHub for Hub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, notice: Notice, _: Origin) {
        let text = match &notice {
            Notice::ShowNotification { title, text } => format!("notify:{title}|{text}"),
            other => format!("hub:{}", other.topic().name()),
        };
        lock(&self.0).push(text);
    }
}

/// The open profile: what Restore gives and the flags the properties read.
struct Profile {
    log: Log,
    restore: Mutex<Restored>,
    unsaved: Mutex<(bool, bool)>,
    unfinished: Mutex<Result<Vec<String>, MainError>>,
}

impl ProfilePort for Profile {
    fn snapshot(&self) -> Result<String, MainError> {
        Ok(String::new())
    }
    fn mode_names(&self) -> Vec<String> {
        vec!["Default".into()]
    }
    fn path(&self) -> Option<String> {
        None
    }
    fn set_path(&self, _: &str) {}
    fn has_unsaved_changes(&self) -> bool {
        lock(&self.unsaved).0
    }
    fn looks_unsaved(&self) -> bool {
        lock(&self.unsaved).1
    }
    fn characters_replaced(&self) -> bool {
        false
    }
    fn save(&self, _: &str) -> Result<(), SaveIssue> {
        Ok(())
    }
    fn create_pending(&self) {}
    fn read_pending(&self, _: &str) -> Result<(), MainError> {
        Ok(())
    }
    fn adopt_pending(&self) {}
    fn open_new(&self) {}
    fn mark_clean(&self) {}
    fn load_warnings(&self) -> Vec<String> {
        Vec::new()
    }
    fn recovery_saved(&self, _: &str) {}
    fn recovery_forget_session(&self) {}
    fn recovery_offer_for(&self, _: Option<&str>) -> Option<Value> {
        None
    }
    fn discard_recovery(&self, path: Option<&str>) {
        lock(&self.log).push(format!("discard_recovery:{path:?}"));
    }
    fn adopt_restored(&self) {
        lock(&self.log).push("adopt_restored".into());
    }
    fn read_recovery(&self, fpath: &str) -> Restored {
        let outcome = *lock(&self.restore);
        if outcome != Restored::Refused {
            let shown = if fpath.is_empty() { "None" } else { fpath };
            lock(&self.log).push(format!("recovery.restore:{shown}"));
        }
        outcome
    }
    fn cant_send_bindings(&self) -> Result<Vec<Value>, MainError> {
        Ok(Vec::new())
    }
    fn binding_device_name(&self, _: &str) -> String {
        String::new()
    }
    fn unfinished_actions(&self) -> Result<Vec<String>, MainError> {
        lock(&self.unfinished).clone()
    }
    fn unfinished_boxes(&self) -> Result<Vec<String>, MainError> {
        lock(&self.unfinished).clone()
    }
}

struct Run(Log);

impl RunPort for Run {
    fn is_running(&self) -> bool {
        false
    }
    fn paused(&self) -> bool {
        false
    }
    fn current_mode(&self) -> String {
        "Default".into()
    }
    fn reset_modes(&self) -> String {
        lock(&self.0).push("reset_modes".into());
        "Start Mode".into()
    }
    fn input_is_running(&self) -> bool {
        false
    }
    fn input_is_inline(&self) -> bool {
        false
    }
    fn input_call(&self, _: &InputCommand) -> Result<(), MainError> {
        Ok(())
    }
    fn run_direct(&self, _: &InputCommand) -> Result<(), MainError> {
        Ok(())
    }
    fn hold_highlight(&self, _: &str) {}
    fn release_highlight(&self, _: &str) {}
    fn suspend_highlight(&self) -> bool {
        false
    }
    fn devices_switching(&self) -> bool {
        false
    }
    fn should_process(&self, _event: &HighlightEvent) -> bool {
        true
    }
}

struct Program {
    log: Log,
    script_path: Mutex<Vec<String>>,
    dirty: Mutex<(bool, bool)>,
    warnings: Mutex<Vec<String>>,
}

impl ProgramPort for Program {
    fn is_main_thread(&self) -> bool {
        true
    }
    fn thread_name(&self) -> String {
        "MainThread".into()
    }
    fn version(&self) -> String {
        "1.0.30".into()
    }
    fn release_name(&self) -> String {
        "R2".into()
    }
    fn executable(&self) -> String {
        "gremlin_app.exe".into()
    }
    fn profile_regex(&self, _: &str) -> Option<String> {
        None
    }
    fn health_broken_count(&self) -> i32 {
        0
    }
    fn ui_scale(&self) -> i32 {
        100
    }
    fn program_folder(&self) -> String {
        "C:\\Program".into()
    }
    fn data_folder(&self) -> String {
        "C:\\Data".into()
    }
    fn profiles_dir(&self) -> PathBuf {
        PathBuf::from("C:\\Users\\Me\\Joystick Gremlin\\profiles")
    }
    fn scripts_dir(&self) -> PathBuf {
        PathBuf::from("D:\\Gremlin Daten\\Skripte ä")
    }
    fn open_folder(&self, folder: &str) {
        lock(&self.log).push(format!("open_folder:{folder}"));
    }
    fn set_restart_on_exit(&self, _: bool) {}
    fn qml_debug_on(&self) -> bool {
        lock(&self.log).iter().any(|l| l == "next_qml_debug:true")
    }
    fn qml_debug_restart_refusal(&self) -> String {
        if lock(&self.log).iter().any(|l| l == "refuse_restart") {
            "refused".to_owned()
        } else {
            String::new()
        }
    }
    fn set_next_start_qml_debug(&self, on: bool) {
        lock(&self.log).push(format!("next_qml_debug:{on}"));
    }
    fn refresh_audio(&self) {
        lock(&self.log).push("refresh_audio".into());
    }
    fn trace_screen_saver(&self, _: &str) {}
    fn persist_log(&self, _: &str) {}
    fn script_path_contains(&self, folder: &str) -> bool {
        lock(&self.script_path).iter().any(|f| f == folder)
    }
    fn script_path_insert(&self, folder: &str) {
        lock(&self.script_path).insert(0, folder.to_owned());
        lock(&self.log).push(format!("script_path_insert:{folder}"));
    }
    fn profile_changed(&self) {
        // The old program's two steps: the shared current profile, then the other scripts forgotten.
        let mut log = lock(&self.log);
        log.push("current_profile".into());
        log.push("forget_other_scripts".into());
    }
    fn logical_unsaved(&self) -> bool {
        lock(&self.dirty).0
    }
    fn osc_unsaved(&self) -> bool {
        lock(&self.dirty).1
    }
    fn reload_logical_device(&self) -> Vec<String> {
        lock(&self.log).push("reload_logical".into());
        lock(&self.warnings).clone()
    }
    fn reload_osc_device(&self) -> Vec<String> {
        lock(&self.log).push("reload_osc".into());
        lock(&self.warnings).clone()
    }
    fn discard_pending_layouts(&self) {
        lock(&self.log).push("discard_pending_layouts".into());
    }
}

/// The Backend object's side: its signals, its UIState's mode and calls on its rules.
struct Object(Log);

impl BackendObject for Object {
    fn js_callable(&self, _: &str) -> bool {
        false
    }
    fn js_call_list(&self) -> JsResult {
        JsResult::default()
    }
    fn js_call_run(&self, _: &str, _: &str) -> JsResult {
        JsResult::default()
    }
    fn emit_own(&self, name: &str, args: &[String]) {
        let tail: String = args.iter().map(|a| format!(":{a}")).collect();
        lock(&self.0).push(format!("own:{name}{tail}"));
    }
    fn emit_ui(&self, name: &str) {
        lock(&self.0).push(format!("ui:{name}"));
    }
    fn set_ui_mode(&self, name: &str) {
        lock(&self.0).push(format!("ui_mode:{name}"));
    }
    fn call(&self, name: &str, args: &Value) -> Value {
        if name == "activate_gremlin" {
            let on = args[0].as_bool().unwrap_or(false);
            lock(&self.0).push(format!("activate:{}", if on { "True" } else { "False" }));
        }
        json!({"ok": null})
    }
}

struct Rig {
    log: Log,
    link: RustBackendLink,
    profile: Arc<Profile>,
    program: Arc<Program>,
    config: Arc<FakeConfig>,
}

fn rig() -> Rig {
    let log: Log = Arc::default();
    let profile = Arc::new(Profile {
        log: Arc::clone(&log),
        restore: Mutex::new(Restored::Refused),
        unsaved: Mutex::new((false, false)),
        unfinished: Mutex::new(Ok(Vec::new())),
    });
    let program = Arc::new(Program {
        log: Arc::clone(&log),
        script_path: Mutex::new(Vec::new()),
        dirty: Mutex::new((false, false)),
        warnings: Mutex::new(Vec::new()),
    });
    let config = FakeConfig::with(&[
        (
            ("ui", "general", "dark-mode"),
            PropertyType::Bool,
            ConfigValue::Bool(false),
        ),
        (
            ("global", "internal", "recent-profiles"),
            PropertyType::List,
            ConfigValue::Json(json!([])),
        ),
    ]);
    let ports = MainPorts {
        profile: Arc::clone(&profile) as Arc<dyn ProfilePort>,
        run: Arc::new(Run(Arc::clone(&log))),
        program: Arc::clone(&program) as Arc<dyn ProgramPort>,
        config: Arc::clone(&config) as Arc<dyn ConfigOwner>,
        notices: Arc::new(Hub(Arc::clone(&log))),
        facts: crate::main_window::hosts::facts(),
    };
    Rig {
        link: RustBackendLink::new(ports),
        log,
        profile,
        program,
        config,
    }
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("list")
        .iter()
        .map(|v| v.as_str().expect("text").to_owned())
        .collect()
}

#[cfg(feature = "qt_base")] // reads `file:` text: Qt's `toLocalFile` (`local_file`)
#[test]
fn the_pure_steps_match_python() {
    let pure = &golden()["pure"];
    for case in pure["recent"].as_array().unwrap() {
        let recent: Vec<Value> = case["recent"].as_array().unwrap().clone();
        let out = updated_recent_profiles(
            &recent,
            case["path"].as_str().unwrap(),
            case["limit"].as_i64().unwrap(),
        );
        assert_eq!(Value::from(out), case["out"], "{case}");
    }
    for case in pure["local"].as_array().unwrap() {
        assert_eq!(
            to_local_path(case["in"].as_str()),
            case["out"].as_str().unwrap(),
            "{case}"
        );
    }
    for case in pure["same"].as_array().unwrap() {
        assert_eq!(
            same_path(case["a"].as_str(), case["b"].as_str()),
            case["out"].as_bool().unwrap(),
            "{case}"
        );
    }
    for case in pure["uri"].as_array().unwrap() {
        assert_eq!(
            folder_uri(std::path::Path::new(case["in"].as_str().unwrap())),
            case["out"].as_str().unwrap(),
            "{case}"
        );
    }
    for case in pure["config_json"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let value = match case["value_kind"].as_str().unwrap() {
            "bool" => ConfigValue::Bool(text == "True"),
            "int" => ConfigValue::Int(text.parse().unwrap()),
            "float" => ConfigValue::Float(text.parse().unwrap()),
            "str" => ConfigValue::Text(text.to_owned()),
            "WindowsPath" => ConfigValue::path(text),
            "HatDirection" => ConfigValue::Hat(
                gremlin_core::config::HatDirection::from_name(
                    text.trim_start_matches("HatDirection."),
                )
                .unwrap(),
            ),
            "list" | "dict" => ConfigValue::Json(case["json"].clone()),
            // `None` is no setting's value in the Rust owner.
            _ => continue,
        };
        assert_eq!(config_json(&value), case["json"], "{case}");
    }
}

/// The old program's events for a Restore that was done: its own `profileChanged` reaches the
/// connected profile change handler first (it was connected before QML's handlers).
fn with_handler(events: &[String], handler: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for event in events {
        if event == "own:profileChanged" {
            out.extend(handler.iter().cloned());
        }
        out.push(event.clone());
    }
    out
}

/// The handler's steps the Rust program keeps: the Rust Scripts models hear `profileChanged` from the hub.
fn handler_steps() -> Vec<String> {
    texts(&golden()["flows"]["profile_change_handler"]["events"])
        .into_iter()
        .filter(|e| e != "scripts_changed")
        .collect()
}

#[test]
fn restore_matches_python() {
    let flows = golden()["flows"].clone();
    for name in [
        "restore_refused_other",
        "restore_refused_untitled_unsaved",
        "restore_unreadable",
        "restore_done",
        "restore_done_untitled",
    ] {
        let case = &flows[name];
        let rig = rig();
        let outcome = if name.contains("refused") {
            Restored::Refused
        } else if name.contains("unreadable") {
            Restored::Unreadable
        } else {
            Restored::Done
        };
        *lock(&rig.profile.restore) = outcome;
        let object = Object(Arc::clone(&rig.log));
        let answer = rig
            .link
            .restore_recovery(&object, case["fpath"].as_str().unwrap());
        assert_eq!(answer, case["answer"].as_bool().unwrap(), "{name}");
        let expected = with_handler(&texts(&case["events"]), &handler_steps());
        assert_eq!(*lock(&rig.log), expected, "{name}");
    }
}

#[test]
fn the_discards_match_python() {
    let flows = golden()["flows"].clone();
    for name in [
        "discard_logical_clean",
        "discard_logical_dirty",
        "discard_logical_warnings",
        "discard_osc_clean",
        "discard_osc_warnings",
    ] {
        let case = &flows[name];
        let rig = rig();
        let dirty = case["dirty"].as_bool().unwrap();
        *lock(&rig.program.warnings) = texts(&case["warnings"]);
        if name.contains("logical") {
            *lock(&rig.program.dirty) = (dirty, false);
            rig.link.discard_logical_device().unwrap();
        } else {
            *lock(&rig.program.dirty) = (false, dirty);
            rig.link.discard_osc_device().unwrap();
        }
        assert_eq!(*lock(&rig.log), texts(&case["events"]), "{name}");
    }
}

#[test]
fn a_profile_change_runs_the_handler_then_the_signal() {
    let rig = rig();
    let object = Object(Arc::clone(&rig.log));
    let mut host = rig.link.host(&object);
    host.emit("profileChanged", &[]);
    drop(host);
    let mut expected = handler_steps();
    expected.push("own:profileChanged".into());
    assert_eq!(*lock(&rig.log), expected);
}

#[test]
fn the_properties_match_python() {
    let flows = golden()["flows"].clone();
    for case in flows["unsaved"].as_array().unwrap() {
        let rig = rig();
        let flag = |k: &str| case[k].as_bool().unwrap();
        *lock(&rig.profile.unsaved) = (flag("unsaved"), flag("looks"));
        *lock(&rig.program.dirty) = (flag("logical"), flag("osc"));
        assert_eq!(
            rig.link.profile_contains_unsaved_changes().unwrap(),
            flag("contains"),
            "{case}"
        );
        assert_eq!(
            rig.link.profile_looks_unsaved().unwrap(),
            flag("looks_unsaved"),
            "{case}"
        );
    }
    for case in flows["recent_profiles"].as_array().unwrap() {
        let rig = rig();
        let value = match &case["value"] {
            Value::Null => ConfigValue::Json(Value::Null),
            other => ConfigValue::Json(other.clone()),
        };
        rig.config
            .set("global", "internal", "recent-profiles", value)
            .unwrap();
        assert_eq!(
            Value::from(rig.link.recent_profiles().unwrap()),
            case["out"],
            "{case}"
        );
    }
    for case in flows["dark_mode"].as_array().unwrap() {
        let rig = rig();
        let value = match &case["value"] {
            Value::Bool(b) => ConfigValue::Bool(*b),
            Value::Number(n) => ConfigValue::Int(n.as_i64().unwrap()),
            _ => ConfigValue::Json(Value::Null),
        };
        rig.config.set("ui", "general", "dark-mode", value).unwrap();
        assert_eq!(
            Value::Bool(rig.link.use_dark_mode().unwrap()),
            case["out"],
            "{case}"
        );
    }
    for case in flows["unfinished"].as_array().unwrap() {
        let rig = rig();
        *lock(&rig.profile.unfinished) = if case["fails"].as_bool().unwrap() {
            Err(MainError::Internal("no library".to_owned()))
        } else {
            Ok(vec!["Map to vJoy".into(), "Macro".into()])
        };
        assert_eq!(
            rig.link.unfinished_actions(),
            case["out"].as_str().unwrap(),
            "{case}"
        );
    }
}

#[test]
fn folders_and_simple_slots_go_to_their_owners() {
    let rig = rig();
    let object = Object(Arc::clone(&rig.log));
    rig.link.open_program_folder().unwrap();
    rig.link.open_data_folder().unwrap();
    rig.link.request_restart(&object).unwrap();
    rig.link.note_save(&object, "Saved p.xml").unwrap();
    rig.link.emit_config_changed().unwrap();
    rig.link.discard_device_bindings_layouts().unwrap();
    rig.link.discard_recovery("").unwrap();
    assert_eq!(
        *lock(&rig.log),
        vec![
            "open_folder:C:\\Program",
            "open_folder:C:\\Data",
            "own:restartRequested",
            "own:saveNoted:Saved p.xml",
            "hub:configChanged",
            "refresh_audio",
            "discard_pending_layouts",
            "discard_recovery:None",
        ]
    );
    assert_eq!(
        rig.link.profiles_folder_url(),
        "file:///C:/Users/Me/Joystick%20Gremlin/profiles"
    );
}

#[test]
fn the_rules_settings_round_trip_through_the_owner() {
    let rig = rig();
    let object = Object(Arc::clone(&rig.log));
    let mut host = rig.link.host(&object);
    host.config_set(
        "global.internal.recent-profiles",
        &json!(["C:\\a.xml", "C:\\b.xml"]),
    );
    assert_eq!(
        host.config_value("global.internal.recent-profiles"),
        json!(["C:\\a.xml", "C:\\b.xml"])
    );
    assert_eq!(host.config_value("ui.general.dark-mode"), json!(false));
    // A setting that does not exist is reported and reads as nothing (the old program: excepthook,
    // the host's default).
    assert_eq!(host.config_value("no.such.key"), Value::Null);
}

/// Race: the hub and the owners are called from many threads at once while the link answers
/// properties; nothing is lost and nothing deadlocks (bounded joins).
#[test]
fn concurrent_property_reads_and_slots_do_not_interfere() {
    let rig = Arc::new(rig());
    let (done, finished) = std::sync::mpsc::channel();
    for i in 0..8 {
        let rig = Arc::clone(&rig);
        let done = done.clone();
        std::thread::spawn(move || {
            for _ in 0..200 {
                let _ = rig.link.profile_contains_unsaved_changes();
                let _ = rig.link.recent_profiles();
                if i % 2 == 0 {
                    rig.link.emit_config_changed().unwrap();
                }
            }
            done.send(()).unwrap();
        });
    }
    for _ in 0..8 {
        finished
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("a thread did not finish");
    }
    let log = lock(&rig.log);
    assert_eq!(
        log.iter().filter(|e| *e == "hub:configChanged").count(),
        4 * 200
    );
    assert_eq!(
        log.iter().filter(|e| *e == "refresh_audio").count(),
        4 * 200
    );
}

/// The golden's file-system cases: a folder `Real Folder\P.xml` and a junction `link` to it,
/// as the saved answers hold them; "{T}" is the fixture's folder.
#[test]
fn paths_follow_links_and_the_stored_case_as_python_resolve_does() {
    let root = std::env::temp_dir().join(format!("main_backend_fs_{}", std::process::id()));
    let _ = std::fs::remove_dir(root.join("link"));
    let _ = std::fs::remove_dir_all(&root);
    let real = root.join("Real Folder");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("P.xml"), "<profile/>").unwrap();
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(root.join("link"))
        .arg(&real)
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
    let t = without_verbatim(&std::fs::canonicalize(&root).unwrap().to_string_lossy());
    let put = |p: &str| p.replace("{T}", &t);
    let take = |p: &str| p.replace(&t, "{T}");
    let cases = &golden()["pure"]["resolve"];
    for case in cases["resolved"].as_array().unwrap() {
        let got = take(&resolved_text(&put(case["in"].as_str().unwrap())));
        assert_eq!(got, case["out"].as_str().unwrap(), "{case}");
    }
    for case in cases["same"].as_array().unwrap() {
        let a = put(case["a"].as_str().unwrap());
        let b = put(case["b"].as_str().unwrap());
        assert_eq!(
            same_path(Some(&a), Some(&b)),
            case["out"].as_bool().unwrap(),
            "{case}"
        );
    }
    let recent_case = &cases["recent"];
    let recent: Vec<Value> = texts(&recent_case["recent"])
        .iter()
        .map(|p| Value::String(put(p)))
        .collect();
    let out = updated_recent_profiles(
        &recent,
        &put(recent_case["path"].as_str().unwrap()),
        recent_case["limit"].as_i64().unwrap(),
    );
    let out: Vec<String> = out.iter().map(|v| take(v.as_str().unwrap())).collect();
    assert_eq!(Value::from(out), recent_case["out"]);
    std::fs::remove_dir(root.join("link")).unwrap();
    std::fs::remove_dir_all(&root).unwrap();
}

// 01 S241: the Debug menu's QML Debug Server item reaches the program through the link: the
// tick reads the program's state, and ticking keeps what the next start gets. Old code: the link
// had neither call (fails to compile).
#[test]
fn the_qml_debug_server_item_goes_to_the_program() {
    let rig = rig();
    assert!(!rig.link.qml_debug_on().unwrap());
    rig.link.set_next_start_qml_debug(true).unwrap();
    assert_eq!(*lock(&rig.log), vec!["next_qml_debug:true"]);
    assert!(rig.link.qml_debug_on().unwrap());
}

// To-do 246: the menu item asks the program whether a restart can happen before it ends
// anything. Old code: the link had no such call (fails to compile).
#[test]
fn the_qml_debug_server_item_asks_the_program_for_a_refusal_first() {
    let rig = rig();
    assert_eq!(rig.link.qml_debug_restart_refusal().unwrap(), "");
    lock(&rig.log).push("refuse_restart".into());
    assert_eq!(rig.link.qml_debug_restart_refusal().unwrap(), "refused");
}
